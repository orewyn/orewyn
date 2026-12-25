//! The loop of the kernel thread, and what it saves when it ends.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::kernel::replay::clock;
use crate::kernel::tick::State;

/// Ticks until `stop`, then saves. A panic ends the loop and saves too, as
/// vanilla does, so that a restart loses seconds and not minutes. Each chunk
/// and file is written whole or not at all; the tick that panicked may be
/// half applied.
pub(super) fn run(state: &mut State, stop: &AtomicBool) {
    let shared = std::sync::Arc::clone(&state.stats);
    let panicked = catch_unwind(AssertUnwindSafe(|| ticks(state, stop))).is_err();
    if panicked {
        shared.liveness.panicked();
    } else {
        // A long save after a stop is no hung tick.
        shared.liveness.stopping();
    }
    // The state may be inconsistent after a panic, so the save may panic too.
    let saved = catch_unwind(AssertUnwindSafe(|| {
        // No tick takes in another chunk, and the save has the cores for itself.
        state.pool.stop_beside();
        state.stow_all();
        state.count_leaves();
        let failed = state.save_all();
        state.report_unsaved(failed);
    }));
    if saved.is_err() {
        shared.liveness.panicked();
    }
    shared.liveness.ended();
}

fn ticks(state: &mut State, stop: &AtomicBool) {
    let interval = state.cfg.tick;
    let mut next = clock::now() + interval;
    while !stop.load(Ordering::Relaxed) {
        state.stats.liveness.beat();
        if state.held() {
            std::thread::sleep(std::time::Duration::from_millis(1));
            next = clock::now() + interval;
            continue;
        }
        let started = clock::now();
        state.run_tick();
        let took = started.elapsed();
        state.stats.add_busy(took);
        state.tick_times.add(took);
        if took > interval {
            tracing::warn!(
                minecraft.operation.duration = took.as_secs_f64(),
                minecraft.operation.limit = interval.as_secs_f64(),
                "a tick took longer than its interval"
            );
        }
        let now = clock::now();
        if next > now {
            std::thread::sleep(next - now);
            next += interval;
        } else {
            next = now + interval;
        }
    }
}
