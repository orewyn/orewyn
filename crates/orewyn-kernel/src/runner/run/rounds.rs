//! When the chunk steps that finished between two ticks are taken in. Each round costs the
//! kernel thread time, so rounds that cost more come further apart, and none starts where it
//! could delay the tick.

use orewyn_model::clock::{Clock as _, SystemClock};
use std::time::{Duration, Instant};

/// The shortest time from the start of one round to the next.
const GAP: Duration = Duration::from_millis(1);
/// A round that follows comes after this many times what the last one took, so that rounds
/// take at most half of the time between ticks, and what arrives is taken in too.
const APART: u32 = 2;
/// The most that one slow round counts for the room that the next one needs: without a limit
/// one could stop all rounds.
const MOST: Duration = Duration::from_millis(10);

pub(super) struct Rounds {
    not_before: Instant,
    took: Duration,
}

impl Rounds {
    pub(super) fn new() -> Self {
        Self {
            not_before: SystemClock.now(),
            took: Duration::ZERO,
        }
    }

    /// Whether a round may start at `now`, with `spare` time before the tick needs the thread.
    pub(super) fn due(&self, now: Instant, spare: Duration) -> bool {
        now >= self.not_before && spare > self.took.min(MOST)
    }

    pub(super) fn ran(&mut self, started: Instant, took: Duration) {
        self.took = took;
        self.not_before = started + took.saturating_mul(APART).max(GAP);
    }

    /// How long the thread may sleep: until the tick, or until a round that waits may start.
    pub(super) fn nap(&self, waits: bool, now: Instant, left: Duration) -> Duration {
        let until = self.not_before.saturating_duration_since(now);
        if waits && !until.is_zero() {
            until.min(left)
        } else {
            left
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn costly_rounds_come_further_apart_and_never_into_the_tick() {
        let mut rounds = Rounds::new();
        let start = SystemClock.now();
        let spare = Duration::from_millis(40);
        assert!(rounds.due(start, spare));
        let took = Duration::from_millis(10);
        rounds.ran(start, took);
        let soon = start + Duration::from_millis(5);
        assert!(!rounds.due(soon, spare), "it cost 10 ms, so 20 ms pass");
        assert_eq!(rounds.nap(true, soon, spare), Duration::from_millis(15));
        assert_eq!(rounds.nap(false, soon, spare), spare);
        let later = start + Duration::from_millis(20);
        assert!(rounds.due(later, spare));
        assert!(!rounds.due(later, took), "no room left before the tick");
        rounds.ran(later, Duration::from_millis(60));
        assert!(rounds.due(later + Duration::from_secs(1), spare));
    }
}
