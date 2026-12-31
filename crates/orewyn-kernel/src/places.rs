//! The places that logins hold until they reach play
//! ([ADR-0350](../../../docs/adr/ADR-0350-a-login-releases-only-its-own-place.md)).

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::kernel::permission_waits::Asking;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The accepted logins that have neither joined nor been abandoned.
#[derive(Debug, Default)]
pub(crate) struct Places {
    /// How many logins of each player are under way.
    pending: BTreeMap<Uuid, u32>,
    /// Logins that were accepted after the edge stopped waiting for the
    /// answer. The next tick abandons them, so a recording holds that.
    pub unanswered: Vec<Uuid>,
    /// Those who left in this tick, whom the player store is not told of yet.
    pub departed: Vec<Uuid>,
    /// Those in play who still wait for a permission plugin.
    pub asking: BTreeMap<EntityId, Asking>,
}

impl Places {
    /// An accepted login of `uuid` takes a place.
    pub(crate) fn hold(&mut self, uuid: Uuid) {
        *self.pending.entry(uuid).or_default() += 1;
    }

    /// One login of `uuid` ended, by joining or by being abandoned.
    pub(crate) fn release(&mut self, uuid: Uuid) {
        if let Some(n) = self.pending.get_mut(&uuid) {
            *n -= 1;
            if *n == 0 {
                self.pending.remove(&uuid);
            }
        }
    }
}

impl State {
    /// The players in play and logging in. A player who is both counts once.
    pub(crate) fn taken_places(&self) -> usize {
        let arriving = self.places.pending.keys();
        self.players.len() + arriving.filter(|u| !self.players.contains_key(u)).count()
    }
}

impl State {
    /// Tells the store of those who left, after what plugins stored on them as
    /// they left.
    pub(crate) fn let_go(&mut self) {
        for uuid in std::mem::take(&mut self.places.departed) {
            // One who is back already is not gone.
            if !self.players.contains_key(&uuid)
                && let Some(store) = &self.player_settings.store
            {
                store.left(uuid);
            }
        }
    }
}
