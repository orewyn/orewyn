//! The gap timer of a region.

/// What the timer says after a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Gap {
    /// One group of sections: no gap, no timer.
    Closed,
    /// Two or more groups since this tick.
    Open(u64),
    /// The gap lasted `split-delay-ticks`: split now.
    Due,
}

/// The state of the timer. `since` holds the earliest start among the
/// regions that joined, when any had a gap.
pub(super) fn gap(groups: usize, since: Option<u64>, tick: u64, delay: u64) -> Gap {
    if groups < 2 {
        return Gap::Closed;
    }
    let started = since.unwrap_or(tick);
    if tick.saturating_sub(started) >= delay {
        Gap::Due
    } else {
        Gap::Open(started)
    }
}
