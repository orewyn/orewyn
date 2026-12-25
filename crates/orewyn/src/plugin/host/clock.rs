//! The epoch clock: the thread that advances the engine's epoch, which the deadlines of plugin
//! calls count in.
//!
//! The epoch only moves while a call runs. Deadlines are set relative to the epoch at the start
//! of a call, so an epoch that stands still between calls changes no deadline
//! ([ADR 0160](../../docs/adr/0160-ticks-cost-what-changed.md)).
//!
//! Waking a sleeping thread costs the caller more than a short call does. So between calls the
//! thread dozes: it looks every [`DOZE`] whether a call runs, and a call wakes nobody. After
//! [`QUIET`] looks with no call it parks, and an instance whose plugins are idle is not woken
//! ([ADR i0343](../../../../docs/adr/i0343-the-epoch-clock-dozes-between-calls.md)).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use wasmtime::Engine;

/// Time between epochs. Deadlines are counted in these.
pub const EPOCH: Duration = Duration::from_millis(1);

/// Time between two looks for a call. A deadline can be late by this much, once in a call.
const DOZE: Duration = Duration::from_millis(2);

/// Looks without a call before the thread parks: two ticks.
const QUIET: u32 = 50;

#[derive(Default)]
struct State {
    /// Calls that run now.
    running: AtomicUsize,
    /// Whether a call started since the thread last looked.
    called: AtomicBool,
    /// Whether the thread sleeps until somebody wakes it.
    parked: AtomicBool,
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
        let thread = crate::kernel::spawn_thread("orewyn-epoch", move || keep(&shared, &engine))?;
        Ok(Self {
            state,
            thread: Some(thread),
        })
    }

    /// A call starts: the clock runs until the result is dropped.
    pub fn run(&self) -> Running {
        self.state.called.store(true, Ordering::Relaxed);
        // Counted before `parked` is read, and the thread does the reverse, so that one of the
        // two sees the other.
        self.state.running.fetch_add(1, Ordering::SeqCst);
        if self.state.parked.load(Ordering::SeqCst) {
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

/// The thread of the clock.
fn keep(state: &State, engine: &Engine) {
    let mut quiet = 0;
    while !state.stop.load(Ordering::SeqCst) {
        if state.running.load(Ordering::SeqCst) > 0 {
            std::thread::sleep(EPOCH);
            engine.increment_epoch();
            state.ticks.fetch_add(1, Ordering::Relaxed);
        } else if state.called.swap(false, Ordering::Relaxed) {
            quiet = 0;
            std::thread::sleep(DOZE);
        } else if quiet < QUIET {
            quiet += 1;
            std::thread::sleep(DOZE);
        } else {
            state.parked.store(true, Ordering::SeqCst);
            // An unpark between the check and the park makes the park return at once.
            if state.running.load(Ordering::SeqCst) == 0 && !state.stop.load(Ordering::SeqCst) {
                std::thread::park();
            }
            state.parked.store(false, Ordering::SeqCst);
            quiet = 0;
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

    #[test]
    fn the_thread_parks_when_no_call_comes_and_the_next_call_wakes_it() {
        let clock = Clock::start(Engine::default()).unwrap();
        let becomes = |parked: bool| {
            (0..10_000).any(|_| {
                std::thread::sleep(EPOCH);
                clock.state.parked.load(Ordering::SeqCst) == parked
            })
        };
        for _ in 0..2 {
            assert!(becomes(true), "with no call it parks");
            let call = clock.run();
            assert!(becomes(false), "a call wakes it");
            assert!(passed(&clock, Duration::from_millis(50)) > 0);
            drop(call);
        }
    }
}
