//! The share of the action queue that one player may fill, so that a player who floods it
//! costs no other player an action ([ADR-0306](../../../../../docs/adr/ADR-0306-limits-the-review-left-open.md)).

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use uuid::Uuid;

use crate::model::action::Acted;
use crate::model::window::{Pass, Window};

/// The most actions of one player that wait in the queue. A client sends a few each tick,
/// so these are some seconds of a kernel that lags, and a sixteenth of the queue of an
/// instance.
pub(super) const ACTIONS_OF_ONE_PLAYER: usize = 1024;

#[derive(Debug, Default)]
struct Counts {
    /// The actions that wait, for each player who has any.
    waiting: BTreeMap<Uuid, usize>,
    /// How often a full queue was logged.
    full: Window,
}

#[derive(Debug, Default)]
pub(super) struct Shares(Mutex<Counts>);

impl Shares {
    fn counts(&self) -> MutexGuard<'_, Counts> {
        // Counts stay usable after a panic elsewhere.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A place for one more action of `player`; `false` when their share is full.
    pub(super) fn take(&self, player: Uuid) -> bool {
        let mut counts = self.counts();
        let waiting = counts.waiting.entry(player).or_default();
        let free = *waiting < ACTIONS_OF_ONE_PLAYER;
        if free {
            *waiting += 1;
        }
        free
    }

    /// The places of actions that left the queue, or never got into it.
    pub(super) fn give_back<'a>(&self, actions: impl IntoIterator<Item = &'a Acted>) {
        let mut counts = self.counts();
        for acted in actions {
            // A replayed action took no place.
            if let Some(waiting) = counts.waiting.get_mut(&acted.uuid) {
                *waiting -= 1;
                if *waiting == 0 {
                    counts.waiting.remove(&acted.uuid);
                }
            }
        }
    }

    /// Says that the whole queue is full, at most once in a window.
    pub(super) fn tell_full(&self) {
        if self.counts().full.pass(Instant::now(), 1) == Pass::Yes {
            tracing::warn!("the client action queue is full; actions are dropped");
        }
    }
}
