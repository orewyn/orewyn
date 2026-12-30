//! The lists as the management protocol reads and changes them.

use std::time::SystemTime;

use std::collections::BTreeMap;
use std::net::IpAddr;

use uuid::Uuid;

use super::bans::{Ban, IpBan};
use super::files::{Operator, Player};
use super::{Access, Lists};
use crate::model::management::{BanRecord, IpBanRecord, ListCall, ManagedPlayer, OperatorRecord};

fn player(uuid: Uuid, name: &str) -> ManagedPlayer {
    ManagedPlayer {
        id: uuid,
        name: name.to_owned(),
    }
}

impl Lists {
    pub(super) fn allowlist(&self) -> impl Iterator<Item = ManagedPlayer> + '_ {
        self.whitelist.values().map(|p| player(p.uuid, &p.name))
    }

    pub(super) fn operators(&self) -> impl Iterator<Item = OperatorRecord> + '_ {
        self.ops.values().map(|o| OperatorRecord {
            player: player(o.uuid, &o.name),
            permission_level: o.level,
            bypasses_player_limit: o.bypasses_player_limit,
        })
    }

    /// The bans that have not run out.
    pub(super) fn bans(&self, now: SystemTime) -> impl Iterator<Item = BanRecord> + '_ {
        let active = self.banned.values().filter(move |b| b.entry.active(now));
        active.map(Ban::record)
    }

    pub(super) fn ip_bans(&self, now: SystemTime) -> impl Iterator<Item = IpBanRecord> + '_ {
        let active = self
            .banned_ips
            .iter()
            .filter(move |(_, b)| b.entry.active(now));
        active.map(|(ip, b)| b.record(*ip))
    }
}

/// Applies a call to one list, whose key `key` reads from an entry to add.
fn apply<K: Ord, T, V>(
    list: &mut BTreeMap<K, V>,
    call: ListCall<T, K>,
    entry: impl Fn(T) -> (K, V),
) {
    match call {
        ListCall::Get => {}
        ListCall::Set(all) => *list = all.into_iter().map(entry).collect(),
        ListCall::Add(more) => list.extend(more.into_iter().map(entry)),
        ListCall::Remove(keys) => keys.iter().for_each(|k| {
            list.remove(k);
        }),
        ListCall::Clear => list.clear(),
    }
}

/// Entries by name, as a client reads a list best.
fn by_name<T>(list: impl Iterator<Item = T>, name: impl Fn(&T) -> &str) -> Vec<T> {
    let mut all: Vec<T> = list.collect();
    all.sort_by(|a, b| name(a).cmp(name(b)));
    all
}

impl Access {
    /// Changes the list in one step, so that a login never sees half of it,
    /// and reads it after. A `Get` writes nothing.
    fn edit<T, K, R>(
        &self,
        call: ListCall<T, K>,
        change: impl FnOnce(&mut Lists, ListCall<T, K>),
        read: impl FnOnce(&Lists) -> R,
    ) -> R {
        if matches!(call, ListCall::Get) {
            return self.read(read);
        }
        self.change(|l| {
            change(l, call);
            read(l)
        })
    }

    /// Calls on the whitelist.
    pub fn edit_allowlist(&self, call: ListCall<ManagedPlayer, Uuid>) -> Vec<ManagedPlayer> {
        let change = |l: &mut Lists, call| {
            apply(&mut l.whitelist, call, |p: ManagedPlayer| {
                let entry = Player {
                    uuid: p.id,
                    name: p.name,
                };
                (p.id, entry)
            });
        };
        self.edit(call, change, |l| by_name(l.allowlist(), |p| &p.name))
    }

    /// Calls on the operators.
    pub fn edit_operators(&self, call: ListCall<OperatorRecord, Uuid>) -> Vec<OperatorRecord> {
        let change = |l: &mut Lists, call| {
            apply(&mut l.ops, call, |o: OperatorRecord| {
                (o.player.id, Operator::from_record(o))
            });
        };
        let read = |l: &Lists| by_name(l.operators(), |o| &o.player.name);
        self.edit(call, change, read)
    }

    /// Calls on the banned players.
    pub fn edit_bans(&self, call: ListCall<BanRecord, Uuid>) -> Vec<BanRecord> {
        let now = self.clock.wall();
        let change = |l: &mut Lists, call| {
            apply(&mut l.banned, call, |b: BanRecord| {
                (b.player.id, Ban::from_record(b, now))
            });
        };
        let read = |l: &Lists| by_name(l.bans(now), |b| &b.player.name);
        self.edit(call, change, read)
    }

    /// Calls on the banned addresses.
    pub fn edit_ip_bans(&self, call: ListCall<IpBanRecord, IpAddr>) -> Vec<IpBanRecord> {
        let now = self.clock.wall();
        let change = |l: &mut Lists, call| {
            apply(&mut l.banned_ips, call, |b: IpBanRecord| {
                (b.ip, IpBan::from_record(b, now))
            });
        };
        self.edit(call, change, |l| l.ip_bans(now).collect())
    }

    /// The player of a name or an ID, if a list knows them.
    #[must_use]
    pub fn known(&self, id: Option<Uuid>, name: Option<&str>) -> Option<ManagedPlayer> {
        self.read(|l| {
            let mut all = l
                .allowlist()
                .chain(l.operators().map(|o| o.player))
                .chain(l.banned.values().map(|b| b.record().player));
            all.find(|p| match id {
                Some(id) => p.id == id,
                None => name.is_some_and(|n| p.name.eq_ignore_ascii_case(n)),
            })
        })
    }
}
