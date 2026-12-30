//! The time of a write, as a region file keeps it for each chunk.

use std::time::UNIX_EPOCH;

use orewyn_model::clock::Clock;

/// The wall time of `clock` in seconds since 1970.
pub(crate) fn seconds(clock: &dyn Clock) -> u32 {
    clock
        .wall()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u32::try_from(d.as_secs()).unwrap_or(u32::MAX))
}
