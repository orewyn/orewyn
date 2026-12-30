//! When to try to start a copy again after one did not start: after 1 second, then twice as
//! long each time, up to 1 minute
//! ([ADR-0592](../../../docs/adr/ADR-0592-a-critical-plugin-is-never-stopped.md)).

use std::time::{Duration, Instant};

use orewyn_model::clock::Clock;

const FIRST: Duration = Duration::from_secs(1);
const MOST: Duration = Duration::from_mins(1);

#[derive(Debug, Default)]
pub(crate) struct Backoff {
    wait: Duration,
    until: Option<Instant>,
}

impl Backoff {
    /// Whether a try may run now.
    pub(crate) fn due(&self, time: &dyn Clock) -> bool {
        self.until.is_none_or(|until| time.now() >= until)
    }

    pub(crate) fn failed(&mut self, time: &dyn Clock) {
        self.wait = (self.wait * 2).clamp(FIRST, MOST);
        self.until = Some(time.now() + self.wait);
    }

    pub(crate) fn succeeded(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use orewyn_model::clock::ManualClock;

    use super::*;

    #[test]
    fn the_wait_doubles_from_a_second_to_a_minute() {
        let time = ManualClock::new(SystemTime::UNIX_EPOCH);
        let mut b = Backoff::default();
        assert!(b.due(&*time));
        let waits: Vec<u64> = (0..8)
            .map(|_| {
                b.failed(&*time);
                b.wait.as_secs()
            })
            .collect();
        assert_eq!(waits, [1, 2, 4, 8, 16, 32, 60, 60]);
        assert!(!b.due(&*time));
        time.advance(MOST);
        assert!(b.due(&*time));
        b.failed(&*time);
        b.succeeded();
        assert!(b.due(&*time));
    }
}
