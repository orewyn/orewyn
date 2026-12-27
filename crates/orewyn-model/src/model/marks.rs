//! The ping IDs that mark the ends of ticks for a test harness.

/// The ping IDs below this are the tick marks of a test harness.
const MARKS_END: i32 = i32::MIN / 2;

/// The pong ID by which a test harness's client says that what it did before is queued: the
/// mark of tick 0, which no tick sends.
pub const SCRIPT_BARRIER: i32 = i32::MIN;

/// The ping ID that marks the end of tick `tick` for a test harness. It is far below the IDs
/// that a plugin is likely to choose, so the harness can tell the two apart.
#[must_use]
pub fn tick_mark(tick: u64) -> i32 {
    // Stops at the end of the range after 2^30 ticks, almost two years.
    let offset = i32::try_from(tick).unwrap_or(i32::MAX);
    i32::MIN.saturating_add(offset).min(MARKS_END - 1)
}

/// The tick that the ping `id` marks, if it is a tick mark.
#[must_use]
pub fn marked_tick(id: i32) -> Option<u64> {
    (id < MARKS_END)
        .then(|| u64::try_from(i64::from(id) - i64::from(i32::MIN)).ok())
        .flatten()
}
