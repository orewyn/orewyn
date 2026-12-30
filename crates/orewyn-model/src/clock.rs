//! The time, from a [`Clock`] that a test controls
//! ([ADR-3265](../../../docs/adr/ADR-3265-time-comes-from-a-clock-that-tests-control.md)).
//! Code takes a clock and never asks the operating system itself.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// Where code reads the time.
pub trait Clock: fmt::Debug + Send + Sync {
    /// The monotonic time, to measure how long something takes and to set deadlines.
    fn now(&self) -> Instant;

    /// The wall time, for what leaves the process or is read by a person.
    fn wall(&self) -> SystemTime;
}

/// The clock of a running instance. Its monotonic time is tokio's, so it stands still and
/// moves with the paused time of a test.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        tokio::time::Instant::now().into_std()
    }

    fn wall(&self) -> SystemTime {
        SystemTime::now()
    }
}

/// A clock that moves only when a test moves it.
#[derive(Debug)]
pub struct ManualClock {
    start: Instant,
    wall: SystemTime,
    passed: Mutex<Duration>,
}

impl ManualClock {
    /// A clock that stands at the wall time `wall`.
    #[must_use]
    pub fn new(wall: SystemTime) -> Arc<Self> {
        Arc::new(Self {
            start: Instant::now(),
            wall,
            passed: Mutex::default(),
        })
    }

    /// Moves both times on by `by`.
    pub fn advance(&self, by: Duration) {
        *self.passed.lock().unwrap_or_else(PoisonError::into_inner) += by;
    }

    fn passed(&self) -> Duration {
        *self.passed.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Instant {
        self.start + self.passed()
    }

    fn wall(&self) -> SystemTime {
        self.wall + self.passed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manual_clock_moves_only_by_hand() {
        let clock = ManualClock::new(SystemTime::UNIX_EPOCH);
        let start = clock.now();
        assert_eq!(clock.now(), start);
        clock.advance(Duration::from_secs(5));
        assert_eq!(clock.now() - start, Duration::from_secs(5));
        assert_eq!(
            clock.wall(),
            SystemTime::UNIX_EPOCH + Duration::from_secs(5)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn the_system_clock_follows_the_paused_time_of_tokio() {
        let start = SystemClock.now();
        tokio::time::advance(Duration::from_hours(1)).await;
        assert_eq!(SystemClock.now() - start, Duration::from_hours(1));
    }
}
