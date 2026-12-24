//! The epoch clock: the thread that advances the engine's epoch, which the deadlines of plugin
//! calls count in.
//!
//! It only runs while a call runs. Deadlines are set relative to the epoch at the start of a
//! call, so an epoch that stands still between calls changes no deadline, and an instance whose
//! plugins are idle is not woken a thousand times a second
//! ([ADR 0160](../../docs/adr/0160-ticks-cost-what-changed.md)).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use wasmtime::Engine;

/// Time between epochs. Deadlines are counted in these.
pub const EPOCH: Duration = Duration::from_millis(1);

#[derive(Default)]
struct State {
    /// Calls that run now.
    running: AtomicUsize,
    /// Epochs that have passed.
    ticks: Arc<AtomicU64>,
    stop: AtomicBool,
}

/// The clock and its thread. Dropping it ends the thread.
pub struct Clock {
    state: Arc<State>,
    thread: Option<JoinHandle<()>>,
}

/// Keeps the clock going while a call runs.
#[must_use = "the clock stops when this is dropped"]
pub struct Running(Arc<State>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.running.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Clock {
    /// Starts the clock of `engine`.
    ///
    /// # Errors
    ///
    /// The operating system could not start the thread.
    pub fn start(engine: Engine) -> std::io::Result<Self> {
        let state = Arc::new(State::default());
        let shared = Arc::clone(&state);
        let thread = crate::kernel::spawn_thread("orewyn-epoch", move || {
            while !shared.stop.load(Ordering::SeqCst) {
                if shared.running.load(Ordering::SeqCst) == 0 {
                    // An unpark between the check and here makes this return at once.
                    std::thread::park();
                    continue;
                }
                std::thread::sleep(EPOCH);
                engine.increment_epoch();
                shared.ticks.fetch_add(1, Ordering::Relaxed);
            }
        })?;
        Ok(Self {
            state,
            thread: Some(thread),
        })
    }

    /// A call starts: the clock runs until the result is dropped.
    pub fn run(&self) -> Running {
        if self.state.running.fetch_add(1, Ordering::SeqCst) == 0 {
            self.wake();
        }
        Running(Arc::clone(&self.state))
    }

    /// The epochs that have passed, counted next to the engine's own epoch.
    /// A call that waits for another copy moves its deadline by the epochs it waited.
    #[must_use]
    pub fn ticks(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.state.ticks)
    }

    fn wake(&self) {
        if let Some(t) = &self.thread {
            t.thread().unpark();
        }
    }
}

impl Drop for Clock {
    fn drop(&mut self) {
        self.state.stop.store(true, Ordering::SeqCst);
        self.wake();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passed(clock: &Clock, wait: Duration) -> u64 {
        let before = clock.ticks().load(Ordering::Relaxed);
        std::thread::sleep(wait);
        clock.ticks().load(Ordering::Relaxed) - before
    }

    #[test]
    fn the_clock_only_runs_while_a_call_runs() {
        let clock = Clock::start(Engine::default()).unwrap();
        assert_eq!(passed(&clock, Duration::from_millis(20)), 0);
        let outer = clock.run();
        let inner = clock.run();
        assert!(passed(&clock, Duration::from_millis(50)) > 0);
        drop(inner);
        assert!(
            passed(&clock, Duration::from_millis(50)) > 0,
            "one call still runs"
        );
        drop(outer);
        // The epoch that was under way may still end.
        std::thread::sleep(EPOCH * 20);
        assert_eq!(passed(&clock, Duration::from_millis(20)), 0);
        let _again = clock.run();
        assert!(passed(&clock, Duration::from_millis(50)) > 0);
    }
}
