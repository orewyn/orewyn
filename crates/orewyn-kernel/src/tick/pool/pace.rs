//! When a phase is worth the workers, and the pause that lets a test hand them any phase
//! ([ADR-0617](../../../../../docs/adr/ADR-0617-a-test-shares-small-phases-with-the-workers.md)).

use orewyn_model::clock::sleep_blocking;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// Below this much work, waking the workers costs more than it saves.
const WORTH_SHARING: Duration = Duration::from_micros(500);

/// What one unit of a repeated phase costs, from the phases before. It only
/// picks the threads that do the work, never the result.
#[derive(Debug, Default)]
pub struct Pace {
    pub(super) unit: Duration,
}

impl Pace {
    pub(super) fn worth_sharing(&self, units: usize) -> bool {
        let units = u32::try_from(units).unwrap_or(u32::MAX);
        self.unit.saturating_mul(units) >= WORTH_SHARING
    }

    /// Takes a rise at once and a fall slowly, so one cheap phase does not
    /// put the next expensive one on a single thread.
    pub(super) fn learn(&mut self, work: Duration, units: usize) {
        let units = u32::try_from(units).unwrap_or(u32::MAX).max(1);
        self.unit = (work / units).max(self.unit * 7 / 8);
    }
}

/// Work that small is done before another worker wakes, so it would finish in order. Unequal
/// pauses make the workers take it and finish out of order. `units` counts those of the phase.
pub(super) fn stagger(units: &AtomicU64) {
    let nth = units.fetch_add(1, Ordering::Relaxed);
    let pause = if nth.is_multiple_of(3) { 300 } else { 20 };
    sleep_blocking(Duration::from_micros(pause));
}
