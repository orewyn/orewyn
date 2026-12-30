//! How many generation and lighting steps run at once: fewer while ticks are late, so that the
//! tick has cores, and more again while they are on time
//! ([ADR-3309](../../../../../docs/adr/ADR-3309-late-ticks-run-fewer-chunk-steps-at-once.md),
//! [ADR-3310](../../../../../docs/adr/ADR-3310-five-ticks-on-time-let-one-more-chunk-step-run.md)).
//!
//! No thread waits for its turn: over the limit a step is put aside, and a step that ends or a
//! limit that rises starts it. Reads of stored chunks do not come here.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::Pool;

/// Ticks on time in a row that let one more step run.
const RECOVERY: u32 = 5;

type Step = Box<dyn FnOnce() + Send>;

/// The limit of one pool, and the steps that are over it.
pub(super) struct Throttle {
    /// The most steps at once: one for each chunk thread.
    most: usize,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// How far the limit is below `most`: at most half of it.
    lowered: usize,
    /// Ticks on time since the last late one, or since the limit last rose.
    on_time: u32,
    running: usize,
    held: VecDeque<Step>,
    /// The threads end: nothing that is put aside starts.
    stopped: bool,
}

impl Throttle {
    fn new(most: usize) -> Self {
        Self {
            most,
            state: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn limit(&self, state: &State) -> usize {
        self.most - state.lowered
    }

    /// Takes a place for `step` and gives it back, or puts it aside.
    fn enter(&self, step: Step) -> Option<Step> {
        let mut state = self.lock();
        if state.running >= self.limit(&state) {
            state.held.push_back(step);
            return None;
        }
        state.running += 1;
        Some(step)
    }

    /// A step ended: the next one that takes its place, if the limit has room for it.
    fn next(&self) -> Option<Step> {
        let mut state = self.lock();
        state.running -= 1;
        if state.stopped || state.running >= self.limit(&state) {
            return None;
        }
        let step = state.held.pop_front()?;
        state.running += 1;
        Some(step)
    }

    /// Runs `step`, and then those put aside while there is room. The thread goes on with them
    /// only while the limit is below the threads, so that another one is free for reads.
    fn run(&self, step: Step) {
        let mut step = self.enter(step);
        while let Some(now) = step {
            now();
            step = self.next();
        }
    }

    /// Moves the limit after a tick. Returns the steps that it now has room for.
    fn tick(&self, late: bool) -> Vec<Step> {
        let mut state = self.lock();
        if late {
            state.on_time = 0;
            state.lowered = (state.lowered + 1).min(self.most / 2);
            return Vec::new();
        }
        if state.lowered == 0 {
            return Vec::new();
        }
        state.on_time += 1;
        if state.on_time < RECOVERY {
            return Vec::new();
        }
        state.on_time = 0;
        state.lowered -= 1;
        let room = self.limit(&state).saturating_sub(state.running);
        let ready = room.min(state.held.len());
        state.held.drain(..ready).collect()
    }

    fn stop(&self) {
        let held = {
            let mut state = self.lock();
            state.stopped = true;
            std::mem::take(&mut state.held)
        };
        drop(held);
    }
}

impl Pool {
    fn throttle(&self) -> &Arc<Throttle> {
        self.throttle
            .get_or_init(|| Arc::new(Throttle::new(self.beside_threads())))
    }

    /// [`Pool::beside`] for a generation or lighting step: no more of them run at once than the
    /// lateness of the ticks allows. `work` must not panic.
    pub(crate) fn step(&self, work: impl FnOnce() + Send + 'static) {
        let throttle = Arc::clone(self.throttle());
        self.beside(move || throttle.run(Box::new(work)));
    }

    /// Notes whether a tick took longer than its limit.
    pub(crate) fn ticked(&self, late: bool) {
        let throttle = self.throttle();
        for step in throttle.tick(late) {
            let throttle = Arc::clone(throttle);
            self.beside(move || throttle.run(step));
        }
    }

    /// Leaves out the steps that are put aside, before the threads end.
    pub(super) fn drop_held_steps(&self) {
        if let Some(throttle) = self.throttle.get() {
            throttle.stop();
        }
    }
}

#[cfg(test)]
mod tests;
