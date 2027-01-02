//! What a test harness uses to line a run up with the ticks: a mark at the end of every tick, a
//! hold between two ticks, frozen block ticks that run one at a time, and a tick that waits for a
//! reload set
//! ([ADR-0105](../../../docs/adr/ADR-0105-the-harness-files-observations-by-tick.md)).
//! An instance that nobody asks does none of this.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::model::PlayerCommand;

use crate::kernel::tick::State;

/// The controls, reached through [`KernelStats::pace`](crate::kernel::KernelStats::pace).
#[derive(Debug, Default)]
pub struct Pace {
    marks: AtomicBool,
    unstarted: AtomicBool,
    hold_every: AtomicU64,
    reload_before: AtomicU64,
    held: AtomicBool,
    frozen: AtomicBool,
    block_steps: AtomicU64,
    skip: AtomicU64,
    reload: Mutex<Option<Result<(), String>>>,
}

impl Pace {
    /// From now on, every player in play gets [`PlayerCommand::TickEnd`] after each tick.
    pub fn mark_ticks(&self) {
        self.marks.store(true, Ordering::SeqCst);
    }

    /// The loop runs no tick until [`Pace::hold_at_multiple`] or [`Pace::release`]. Set before
    /// the loop starts, so that no tick runs by the wall clock.
    pub(crate) fn hold_start(&self) {
        self.unstarted.store(true, Ordering::SeqCst);
    }

    /// Stops the loop after the next tick whose number is a multiple of `every`.
    pub fn hold_at_multiple(&self, every: u64) {
        self.hold_every.store(every, Ordering::SeqCst);
        self.unstarted.store(false, Ordering::SeqCst);
    }

    /// Ends the hold of [`Pace::hold_at_multiple`].
    pub fn release(&self) {
        self.hold_every.store(0, Ordering::SeqCst);
        self.unstarted.store(false, Ordering::SeqCst);
        self.held.store(false, Ordering::SeqCst);
    }

    /// From now on no scheduled or random tick of a block runs, and their clock stands still,
    /// as in vanilla's `/tick freeze`. Players and plugins still act.
    // test surface: tests hold the block ticks to step them.
    pub fn freeze_block_ticks(&self) {
        self.frozen.store(true, Ordering::SeqCst);
    }

    /// Lets one more tick of blocks run while they are frozen.
    // test surface: tests hold the block ticks to step them.
    pub fn step_block_ticks(&self) {
        self.block_steps.fetch_add(1, Ordering::SeqCst);
    }

    /// Whether the blocks of a step of [`Pace::step_block_ticks`] have yet to tick.
    #[must_use]
    pub fn has_block_steps(&self) -> bool {
        self.block_steps.load(Ordering::SeqCst) > 0
    }

    /// Whether blocks tick in the tick that starts now.
    pub(crate) fn blocks_tick(&self) -> bool {
        !self.frozen.load(Ordering::SeqCst) || self.has_block_steps()
    }

    /// Takes the step that runs now, if one waits. Only once the worlds have ticked: until
    /// then [`Pace::has_block_steps`] says that it waits.
    pub(crate) fn take_block_step(&self) {
        let _ = self
            .block_steps
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1));
    }

    /// The loop does not run tick `tick` until it has applied a reload set.
    pub fn await_reload_before(&self, tick: u64) {
        self.reload_before.store(tick, Ordering::SeqCst);
    }

    /// The next `ticks` ticks each start as soon as the one before is done, as in a
    /// sprint, but no client is told and no game rate changes. A test skips a wait with it.
    pub fn skip(&self, ticks: u64) {
        self.skip.store(ticks, Ordering::SeqCst);
    }

    /// Whether ticks of [`Pace::skip`] are still to run.
    pub(crate) fn skipping(&self) -> bool {
        self.skip.load(Ordering::SeqCst) > 0
    }

    /// Counts a tick that ran against [`Pace::skip`].
    pub(crate) fn skipped(&self) {
        let _ = self
            .skip
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1));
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
        let mut held = pace.unstarted.load(Ordering::SeqCst)
            || (every != 0 && self.tick != 0 && self.tick.is_multiple_of(every));
        if !held && pace.reload_before.load(Ordering::SeqCst) == self.tick + 1 {
            held = !self.apply_waiting_reload();
            if !held {
                pace.reload_before.store(0, Ordering::SeqCst);
            }
        }
        pace.held.store(held, Ordering::SeqCst);
        // In lockstep an answer of the database is in the next tick, as a chunk is in its own
        // ([ADR-3030](../../../docs/adr/ADR-3030-the-harness-waits-for-database-answers.md)).
        // Not part of the flag: the harness reads that as the hold that it asked for.
        held || (self.cfg.held_start && self.worlds.awaits_answers())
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
        // After the mark, which leaves with what the tick sent.
        self.events.tick_ended();
    }
}
