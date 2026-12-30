//! The deadlines of the waits, from the same clock as an instance's.

use std::time::Duration;

use orewyn_model::clock::{Clock as _, SystemClock};
use tokio::time::Instant;

/// The deadline `time` from now.
pub(crate) fn after(time: Duration) -> Instant {
    Instant::from_std(SystemClock.now() + time)
}

/// How long is left until `deadline`.
pub(crate) fn left(deadline: Instant) -> Duration {
    deadline
        .into_std()
        .saturating_duration_since(SystemClock.now())
}
