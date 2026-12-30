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

    /// How long ago `earlier` was.
    fn since(&self, earlier: Instant) -> Duration {
        self.now().saturating_duration_since(earlier)
    }
}

/// A clock as a part of a struct holds it: the [`SystemClock`] unless another is given.
#[derive(Debug, Clone)]
pub struct SharedClock(pub Arc<dyn Clock>);

impl Default for SharedClock {
    fn default() -> Self {
        Self(Arc::new(SystemClock))
    }
}

impl std::ops::Deref for SharedClock {
    type Target = dyn Clock;

    fn deref(&self) -> &Self::Target {
        &*self.0
    }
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

/// Waits for `duration` of tokio's time, which a paused test moves.
pub async fn sleep(duration: Duration) {
    tokio::time::sleep(duration).await;
}

/// Waits until tokio's time reaches `deadline`, a time of [`SystemClock`]. With a clock that
/// a test moves, wait for `deadline - clock.now()` instead: this would not move with it.
pub async fn sleep_until(deadline: Instant) {
    tokio::time::sleep_until(deadline.into()).await;
}

/// Blocks the thread for `duration`. For a thread that has no runtime.
pub fn sleep_blocking(duration: Duration) {
    std::thread::sleep(duration);
}

/// A timer of tokio's time whose first tick is after `every`.
#[must_use]
pub fn ticks(every: Duration) -> tokio::time::Interval {
    tokio::time::interval_at(tokio::time::Instant::now() + every, every)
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
