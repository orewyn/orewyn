//! Ends a process whose instance no longer ticks, so that the service manager
//! restarts it
//! ([ADR-0330](../../../../docs/adr/ADR-0330-end-a-process-that-no-longer-ticks.md)).

use std::sync::Arc;
use std::time::Duration;

use crate::clock::{self, Clock};
use crate::kernel::{KernelStats, Life};

/// How often the watchdog looks.
const POLL: Duration = Duration::from_millis(100);
/// Longest save after a panic, when no tick limit is set.
const PANIC_SAVE: Duration = Duration::from_secs(60);

/// Why the kernel will not tick again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Failure {
    /// One tick has run for longer than the limit.
    Hung(Duration),
    /// The kernel thread panicked. What could be saved is saved.
    Panicked,
}

/// Waits until the kernel has failed. `None` once it has stopped as asked.
/// A `limit` of `None` watches for panics only.
pub(super) fn wait(
    stats: &Arc<KernelStats>,
    limit: Option<Duration>,
    clock: &dyn Clock,
) -> Option<Failure> {
    let liveness = &stats.liveness;
    let mut beats = liveness.beats();
    let mut since = clock.now();
    let mut panicked = false;
    loop {
        clock::sleep_blocking(POLL);
        match liveness.life() {
            Life::Running => {
                let now = liveness.beats();
                if now != beats {
                    (beats, since) = (now, clock.now());
                } else if limit.is_some_and(|l| clock.since(since) > l) {
                    return Some(Failure::Hung(clock.since(since)));
                }
            }
            // The save has as long as a tick has.
            Life::Panicked => {
                if !panicked {
                    (panicked, since) = (true, clock.now());
                }
                if clock.since(since) > limit.unwrap_or(PANIC_SAVE) {
                    return Some(Failure::Panicked);
                }
            }
            Life::Stopping => {}
            Life::Ended => return None,
            Life::EndedAfterPanic => return Some(Failure::Panicked),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test fails loudly")]
mod tests {
    use super::*;
    use crate::clock::SystemClock;

    #[test]
    fn a_long_save_after_a_stop_is_no_hung_tick() {
        let stats = Arc::new(KernelStats::default());
        stats.liveness.stopping();
        let watched = Arc::clone(&stats);
        let limit = Some(Duration::from_millis(1));
        let watchdog =
            crate::kernel::spawn_thread("test", move || wait(&watched, limit, &SystemClock))
                .unwrap();
        clock::sleep_blocking(POLL * 3);
        stats.liveness.ended();
        assert_eq!(watchdog.join().unwrap(), None);
    }
}
