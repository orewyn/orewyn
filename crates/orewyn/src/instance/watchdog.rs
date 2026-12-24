//! Ends a process whose instance no longer ticks, so that the service manager
//! restarts it
//! ([ADR i0427](../../../../docs/adr/i0427-end-a-process-that-no-longer-ticks.md)).

use std::sync::Arc;
use std::time::Duration;

use crate::kernel::replay::clock;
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
pub(super) fn wait(stats: &Arc<KernelStats>, limit: Option<Duration>) -> Option<Failure> {
    let liveness = &stats.liveness;
    let mut beats = liveness.beats();
    let mut since = clock::now();
    loop {
        std::thread::sleep(POLL);
        match liveness.life() {
            Life::Running => {
                let now = liveness.beats();
                if now != beats {
                    (beats, since) = (now, clock::now());
                } else if limit.is_some_and(|l| since.elapsed() > l) {
                    return Some(Failure::Hung(since.elapsed()));
                }
            }
            // The save has as long as a tick has.
            Life::Panicked => {
                if liveness.beats() != beats {
                    (beats, since) = (liveness.beats(), clock::now());
                }
                if since.elapsed() > limit.unwrap_or(PANIC_SAVE) {
                    return Some(Failure::Panicked);
                }
            }
            Life::Ended => return None,
            Life::EndedAfterPanic => return Some(Failure::Panicked),
        }
    }
}
