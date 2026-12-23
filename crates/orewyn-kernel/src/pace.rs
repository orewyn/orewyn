//! What a test harness uses to line a run up with the ticks: a mark at the end of every tick, a
//! hold between two ticks, and a tick that waits for a reload set
//! ([ADR 0134](../../../docs/adr/0134-the-harness-files-observations-by-tick.md)).
//! An instance that nobody asks does none of this.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use orewyn_model::PlayerCommand;

use crate::tick::State;

/// The controls, reached through [`KernelStats::pace`](crate::KernelStats::pace).
#[derive(Debug, Default)]
pub struct Pace {
    marks: AtomicBool,
    hold_every: AtomicU64,
    reload_before: AtomicU64,
    held: AtomicBool,
    reload: Mutex<Option<Result<(), String>>>,
}

impl Pace {
    /// From now on, every player in play gets [`PlayerCommand::TickEnd`] after each tick.
    pub fn mark_ticks(&self) {
        self.marks.store(true, Ordering::SeqCst);
    }

    /// Stops the loop after the next tick whose number is a multiple of `every`.
    pub fn hold_at_multiple(&self, every: u64) {
        self.hold_every.store(every, Ordering::SeqCst);
    }

    /// Ends the hold of [`Pace::hold_at_multiple`].
    pub fn release(&self) {
        self.hold_every.store(0, Ordering::SeqCst);
        self.held.store(false, Ordering::SeqCst);
    }

    /// The loop does not run tick `tick` until it has applied a reload set.
    pub fn await_reload_before(&self, tick: u64) {
        self.reload_before.store(tick, Ordering::SeqCst);
    }

    /// Whether the loop waits now, for a release or for a reload set.
    #[must_use]
    pub fn is_held(&self) -> bool {
        self.held.load(Ordering::SeqCst)
    }

    /// What the last reload set gave: `Err` names why it was rolled back.
    #[must_use]
    pub fn reload_outcome(&self) -> Option<Result<(), String>> {
        self.reload.lock().ok().and_then(|r| r.clone())
    }

    pub(crate) fn reloaded(&self, outcome: &Result<(), String>) {
        if let Ok(mut r) = self.reload.lock() {
            *r = Some(outcome.clone());
        }
    }
}

impl State {
    /// Whether the loop must wait before the next tick. Applies the reload set
    /// that a tick waits for.
    pub(crate) fn held(&mut self) -> bool {
        let stats = std::sync::Arc::clone(&self.stats);
        let pace = stats.pace();
        let every = pace.hold_every.load(Ordering::SeqCst);
        let mut held = every != 0 && self.tick.is_multiple_of(every);
        if !held && pace.reload_before.load(Ordering::SeqCst) == self.tick + 1 {
            held = !self.apply_waiting_reload();
            if !held {
                pace.reload_before.store(0, Ordering::SeqCst);
            }
        }
        pace.held.store(held, Ordering::SeqCst);
        held
    }

    /// Tells each client that the tick is over: every command before the mark is of this tick or
    /// an earlier one.
    pub(crate) fn mark_tick(&self) {
        if self.stats.pace().marks.load(Ordering::SeqCst) {
            for client in self.clients.values() {
                // A full queue loses the mark; the next one carries a later tick.
                let _ = client.try_send(PlayerCommand::TickEnd(self.tick));
            }
        }
    }
}
