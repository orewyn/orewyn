//! The operators and bans as the instances of a cluster share them: one value
//! for each entry, by key, and `null` for one that was removed
//! ([ADR-0468](../../../../docs/adr/ADR-0468-the-cluster-shares-bans-and-operators.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;
use std::sync::{MutexGuard, PoisonError};

use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::sync::mpsc;
use uuid::Uuid;

use super::bans::{Ban, IpBan};
use super::files::Operator;
use super::{Access, Lists};
use super::{login, notices};

/// The start of every key of a shared entry.
pub const SHARED: &str = "access/";

const OPERATOR: &str = "access/op/";
const BAN: &str = "access/ban/";
const IP_BAN: &str = "access/ip/";

/// The value of an entry that was removed.
const REMOVED: &[u8] = b"null";

/// One entry: its key and its value.
pub type SharedEntry = (String, Vec<u8>);

/// The changes that wait to be shared, each with all of its entries.
const WAITING: usize = 1024;

/// A shared entry that cannot be used.
#[derive(Debug, thiserror::Error)]
#[error("not an entry of an access list: {0}")]
pub struct NotShared(String);

fn value(entry: &impl Serialize) -> Option<Vec<u8>> {
    serde_json::to_vec(entry)
        .inspect_err(
            |e| tracing::warn!(exception.message = %e, "an access list entry is not shared"),
        )
        .ok()
}

fn entries(lists: &Lists) -> BTreeMap<String, Vec<u8>> {
    let ops = lists.ops.iter();
    let ops = ops.filter_map(|(id, o)| Some((format!("{OPERATOR}{id}"), value(o)?)));
    let banned = lists.banned.iter();
    let banned = banned.filter_map(|(id, b)| Some((format!("{BAN}{id}"), value(b)?)));
    let ips = lists.banned_ips.iter();
    let ips = ips.filter_map(|(ip, b)| Some((format!("{IP_BAN}{ip}"), value(b)?)));
    ops.chain(banned).chain(ips).collect()
}

/// The entries that turn the lists `before` into `after`.
pub(super) fn changed(before: &Lists, after: &Lists) -> Vec<SharedEntry> {
    let (mut old, new) = (entries(before), entries(after));
    let set: Vec<SharedEntry> = new
        .into_iter()
        .filter(|(key, value)| old.remove(key).as_ref() != Some(value))
        .collect();
    let removed = old.into_keys().map(|key| (key, REMOVED.to_vec()));
    set.into_iter().chain(removed).collect()
}

fn parse<T: DeserializeOwned>(value: &[u8]) -> Result<Option<T>, NotShared> {
    serde_json::from_slice(value).map_err(|e| NotShared(e.to_string()))
}

fn put<K: Ord, V>(list: &mut BTreeMap<K, V>, key: K, entry: Option<V>) {
    match entry {
        Some(entry) => list.insert(key, entry),
        None => list.remove(&key),
    };
}

fn apply(lists: &mut Lists, key: &str, value: &[u8]) -> Result<(), NotShared> {
    let unknown = || NotShared(format!("the key {key:?}"));
    let uuid = |id: &str| id.parse::<Uuid>().map_err(|_| unknown());
    if let Some(id) = key.strip_prefix(OPERATOR) {
        let entry: Option<Operator> = parse(value)?;
        if entry.as_ref().is_some_and(|o| o.level > 4) {
            return Err(NotShared("an operator level above 4".to_owned()));
        }
        put(&mut lists.ops, uuid(id)?, entry);
    } else if let Some(id) = key.strip_prefix(BAN) {
        put(&mut lists.banned, uuid(id)?, parse::<Ban>(value)?);
    } else if let Some(ip) = key.strip_prefix(IP_BAN) {
        let ip: IpAddr = ip.parse().map_err(|_| unknown())?;
        put(&mut lists.banned_ips, ip, parse::<IpBan>(value)?);
    } else {
        return Err(unknown());
    }
    Ok(())
}

fn send(to: Option<&mpsc::Sender<Vec<SharedEntry>>>, entries: Vec<SharedEntry>) {
    if let Some(to) = to
        && !entries.is_empty()
        && to.try_send(entries).is_err()
    {
        tracing::warn!("a change of an access list is not shared: too many wait");
    }
}

impl Access {
    fn shared(&self) -> MutexGuard<'_, Option<mpsc::Sender<Vec<SharedEntry>>>> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn change<T>(&self, f: impl FnOnce(&mut Lists) -> T) -> T {
        self.write(true, f)
    }

    /// Changes the lists; `share` says whether the change was made here.
    fn write<T>(&self, share: bool, f: impl FnOnce(&mut Lists) -> T) -> T {
        let mut lists = self.lists.write().unwrap_or_else(PoisonError::into_inner);
        // ponytail: a copy of all lists for each change. Upgrade path: each
        // method names what it changed, when lists are too large to copy.
        let shared = self.shared().clone().filter(|_| share);
        let heard = self.notices.heard();
        let before = (heard || shared.is_some()).then(|| lists.clone());
        let listed = login::listed(&lists);
        let out = f(&mut lists);
        if !listed.is_subset(&login::listed(&lists)) {
            self.live.recheck_players();
        }
        if let Some(before) = before {
            self.notices
                .send(notices::changes(&before, &lists, self.clock.wall()));
            // Sent under the lock, so that the entries leave in the order of the changes.
            if let Some(shared) = shared {
                send(Some(&shared), changed(&before, &lists));
            }
        }
        if let Some(files) = &self.files
            && let Err(e) = files.write(&lists)
        {
            tracing::warn!(exception.message = %e, "an access list was not saved");
        }
        out
    }

    /// Hears the entries of every later change of the operators and the bans
    /// that was made here, to share them. A later call replaces the listener.
    #[must_use]
    pub fn share(&self) -> mpsc::Receiver<Vec<SharedEntry>> {
        let (to, from) = mpsc::channel(WAITING);
        *self.shared() = Some(to);
        from
    }

    /// Takes entries that other instances of the cluster wrote, in one change.
    /// One that is no entry is logged and skipped.
    pub fn take_shared(&self, taken: &[SharedEntry]) {
        self.write(false, |lists| {
            for (key, value) in taken {
                if let Err(e) = apply(lists, key, value) {
                    tracing::warn!(
                        exception.message = %e,
                        "a shared entry of an access list was skipped"
                    );
                }
            }
        });
        // The kernel looks at who may stay, and at each operator level.
        self.live.recheck_players();
    }

    /// Sends the listener of [`Self::share`] the entries whose key is not in
    /// `known`: what the cluster does not have yet.
    pub fn share_unshared(&self, known: &BTreeSet<&str>) {
        let shared = self.shared().clone();
        // Sent under the lock, as a change is, so that no later change of an
        // entry leaves before it.
        self.read(|lists| {
            let mut all = entries(lists);
            all.retain(|key, _| !known.contains(key.as_str()));
            send(shared.as_ref(), all.into_iter().collect());
        });
    }
}
