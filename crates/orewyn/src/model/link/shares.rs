//! The share of a queue that one player may fill, so that a player who floods it costs no
//! other player a place ([ADR-0306](../../../../../docs/adr/ADR-0306-limits-the-review-left-open.md)).

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use uuid::Uuid;

use crate::model::window::{Pass, Window};

/// The most actions of one player that wait in the queue. A client sends a few each tick,
/// so these are some seconds of a kernel that lags, and a sixteenth of the queue of an
/// instance.
const ACTIONS_OF_ONE_PLAYER: usize = 1024;

/// The most client changes of one player that wait in the presence queue. A client says a
/// few each tick at most, so these are a second or more of a kernel that lags.
const CHANGES_OF_ONE_PLAYER: usize = 64;

#[derive(Debug, Default)]
struct Counts {
    /// What waits, for each player who has any.
    waiting: BTreeMap<Uuid, usize>,
    /// What waits of all players together.
    total: usize,
    /// How often a full queue was logged.
    full: Window,
}

#[derive(Debug)]
pub(super) struct Shares {
    counts: Mutex<Counts>,
    /// The most places of one player.
    each: usize,
    /// The most places of all players together.
    all: usize,
}

impl Shares {
    /// The places of the action queue, which bounds them together itself.
    pub(super) fn actions() -> Self {
        Self::new(ACTIONS_OF_ONE_PLAYER, usize::MAX)
    }

    /// The places of client changes in the presence queue. Together they take half of it,
    /// so that the other half is free for joins and leaves.
    pub(super) fn changes(presence_capacity: usize) -> Self {
        Self::new(CHANGES_OF_ONE_PLAYER, presence_capacity / 2)
    }

    fn new(each: usize, all: usize) -> Self {
        Self {
            counts: Mutex::default(),
            each,
            all,
        }
    }

    fn counts(&self) -> MutexGuard<'_, Counts> {
        // Counts stay usable after a panic elsewhere.
        self.counts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A place for one more of `player`; `false` when their share or the whole is full.
    pub(super) fn take(&self, player: Uuid) -> bool {
        let mut counts = self.counts();
        if counts.total >= self.all || counts.waiting.get(&player) >= Some(&self.each) {
            return false;
        }
        *counts.waiting.entry(player).or_default() += 1;
        counts.total += 1;
        true
    }

    /// The places of what left the queue, or never got into it, by player.
    pub(super) fn give_back(&self, players: impl IntoIterator<Item = Uuid>) {
        let mut counts = self.counts();
        for player in players {
            // What was replayed took no place.
            if let Some(waiting) = counts.waiting.get_mut(&player) {
                *waiting -= 1;
                if *waiting == 0 {
                    counts.waiting.remove(&player);
                }
                counts.total -= 1;
            }
        }
    }

    /// Whether to log that the queue is full now: at most once in a window.
    pub(super) fn tell_full(&self) -> bool {
        self.counts().full.pass(Instant::now(), 1) == Pass::Yes
    }
}
