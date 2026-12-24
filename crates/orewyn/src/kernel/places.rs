//! The places that logins hold until they reach play
//! ([ADR i0490](../../../../docs/adr/i0490-a-login-releases-only-its-own-place.md)).

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::kernel::tick::State;

/// The accepted logins that have neither joined nor been abandoned.
#[derive(Debug, Default)]
pub(crate) struct Places {
    /// How many logins of each player are under way.
    pending: BTreeMap<Uuid, u32>,
    /// Logins that were accepted after the edge stopped waiting for the
    /// answer. The next tick abandons them, so a recording holds that.
    pub unanswered: Vec<Uuid>,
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
