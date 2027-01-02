//! The loop of the kernel thread, and what it saves when it ends.

use orewyn_model::clock::sleep_blocking;
use orewyn_model::clock::{Clock as _, SystemClock};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::kernel::tick::State;

mod rounds;
use rounds::Rounds;

/// Ticks until `stop`, then saves. A panic ends the loop and saves too, as
/// vanilla does, so that a restart loses seconds and not minutes. Each chunk
/// and file is written whole or not at all; the tick that panicked may be
/// half applied.
pub(super) fn run(state: &mut State, stop: &AtomicBool) {
    let shared = Arc::clone(&state.stats);
    let panicked = catch_unwind(AssertUnwindSafe(|| ticks(state, stop))).is_err();
    if panicked {
        shared.liveness.panicked();
    } else {
        // A long save after a stop is no hung tick.
        shared.liveness.stopping();
    }
    // The state may be inconsistent after a panic, so what follows may panic too. The
    // goodbyes have a guard of their own, so that they never cost the save.
    let farewell = catch_unwind(AssertUnwindSafe(|| {
        state.stow_all();
        state.say_goodbyes();
    }));
    let saved = catch_unwind(AssertUnwindSafe(|| {
        // No tick takes in another chunk, and the save has the cores for itself.
        if let Some(pool) = Arc::get_mut(&mut state.pool) {
            pool.stop_beside();
        }
        let failed = state.save_all();
        let complete = state.unsaved(failed.clone()).is_empty();
        state.report_unsaved(failed);
        state.answer_saves_at_stop(complete);
    }));
    if farewell.is_err() || saved.is_err() {
        shared.liveness.panicked();
    }
    shared.liveness.ended();
}

fn ticks(state: &mut State, stop: &AtomicBool) {
    let mut next = SystemClock.now() + state.tick_interval();
    state.events.wake_this_thread();
    state.worlds.wake_this_thread();
    state.pool.wake().listen_here();
    let mut rounds = Rounds::new();
    while !stop.load(Ordering::Relaxed) {
        state.stats.liveness.beat();
        if state.held() {
            sleep_blocking(Duration::from_millis(1));
            next = SystemClock.now() + state.tick_interval();
            continue;
        }
        let started = SystemClock.now();
        state.run_tick();
        state.worlds.settle_signal();
        state.stats.pace().skipped();
        let took = SystemClock.since(started);
        state.stats.add_busy(took);
        state.tick_times.add(took);
        // What the tick set the rate to counts for the wait after it.
        let interval = state.tick_interval();
        // A rate over the normal one is a wish: only 50 milliseconds are a limit.
        let limit = interval.max(state.cfg.tick);
        let late = took > limit;
        state.pool.ticked(late);
        if late {
            tracing::warn!(
                minecraft.operation.duration = took.as_secs_f64(),
                minecraft.operation.limit = limit.as_secs_f64(),
                "a tick took longer than its interval"
            );
        }
        let now = SystemClock.now();
        if next > now {
            take_in_until(state, stop, &mut rounds, next);
            next += interval;
        } else {
            state.actions.opens = Some(now);
            next = now + interval;
        }
    }
    // A command typed before `stop` waits for a tick that does not come.
    state.post_console();
}

/// No batch is taken in this close to the next tick, so that the tick starts in time.
const MARGIN: Duration = Duration::from_millis(5);

/// Waits for the next tick, taking in what arrives and the chunk steps that finish
/// meanwhile. With nothing to do this is one sleep.
fn take_in_until(state: &mut State, stop: &AtomicBool, rounds: &mut Rounds, next: Instant) {
    state.intake.point = 0;
    while !stop.load(Ordering::Relaxed) {
        let now = SystemClock.now();
        let left = next.saturating_duration_since(now);
        if left.is_zero() {
            break;
        }
        let spare = left.saturating_sub(MARGIN);
        let finished = state.pool.wake().is_raised();
        let round = finished && rounds.due(now, spare);
        if !spare.is_zero() && (round || state.can_take_now()) {
            if round {
                state.pool.wake().lower();
                state.intake.chunks_due = true;
            }
            state.intake();
            let took = SystemClock.since(now);
            state.stats.add_busy(took);
            if round {
                rounds.ran(now, took);
            }
        } else {
            std::thread::park_timeout(rounds.nap(finished, now, left));
        }
    }
    state.actions.opens = next.checked_sub(MARGIN);
}
