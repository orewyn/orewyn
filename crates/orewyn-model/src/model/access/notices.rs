//! What changed, told to whoever listens. The store says it for the lists,
//! whoever changed them: a command, RCON or a management client.

use std::sync::Arc;
use std::time::SystemTime;

use tokio::sync::broadcast;

use super::Lists;
use crate::model::management::Notice;

/// Changes that wait for a listener. One that falls further behind is told.
const WAITING: usize = 1024;

/// What one change made true, sent as one.
pub type Change = Arc<Vec<Notice>>;

/// The sender of [`Change`]s of an instance.
#[derive(Debug, Clone)]
pub struct Notices(broadcast::Sender<Change>);

impl Default for Notices {
    fn default() -> Self {
        Self(broadcast::channel(WAITING).0)
    }
}

impl Notices {
    /// Hears every change from now on.
    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<Change> {
        self.0.subscribe()
    }

    /// Whether anyone listens.
    pub(super) fn heard(&self) -> bool {
        self.0.receiver_count() > 0
    }

    /// Tells the listeners.
    pub fn send(&self, notices: Vec<Notice>) {
        if !notices.is_empty() {
            // No listener is no error.
            let _ = self.0.send(Arc::new(notices));
        }
    }
}

/// The entries that `after` has no more, then those that are new or changed.
fn diff<K: Ord, V: PartialEq>(
    out: &mut Vec<Notice>,
    before: impl Iterator<Item = (K, V)>,
    after: impl Iterator<Item = (K, V)>,
    added: impl Fn(V) -> Notice,
    removed: impl Fn(V) -> Notice,
) {
    let mut old: std::collections::BTreeMap<K, V> = before.collect();
    let mut new = Vec::new();
    for (key, value) in after {
        if old.remove(&key).as_ref() != Some(&value) {
            new.push(value);
        }
    }
    out.extend(old.into_values().map(removed));
    out.extend(new.into_iter().map(added));
}

/// What turns the lists `before` into `after`.
pub(super) fn changes(before: &Lists, after: &Lists, now: SystemTime) -> Vec<Notice> {
    let mut out = Vec::new();
    diff(
        &mut out,
        before.allowlist().map(|p| (p.id, p)),
        after.allowlist().map(|p| (p.id, p)),
        Notice::Allowed,
        Notice::Disallowed,
    );
    diff(
        &mut out,
        before.operators().map(|o| (o.player.id, o)),
        after.operators().map(|o| (o.player.id, o)),
        Notice::Opped,
        Notice::Deopped,
    );
    diff(
        &mut out,
        before.bans(now).map(|b| (b.player.id, b)),
        after.bans(now).map(|b| (b.player.id, b)),
        Notice::Banned,
        |b| Notice::Pardoned(b.player),
    );
    diff(
        &mut out,
        before.ip_bans(now).map(|b| (b.ip, b)),
        after.ip_bans(now).map(|b| (b.ip, b)),
        Notice::IpBanned,
        |b| Notice::IpPardoned(b.ip),
    );
    out
}
