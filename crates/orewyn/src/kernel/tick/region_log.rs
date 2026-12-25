//! The log lines of a change to the regions of a world.

use crate::kernel::region::Change;
use crate::model::RegionKey;

/// Logs that a region opened, closed, merged or split in this tick.
pub(super) fn changed(world: &str, change: &Change, tick: u64) {
    match change {
        Change::Opened(k) => tracing::debug!(
            minecraft.world.id = %world,
            minecraft.world.region.id = %k,
            minecraft.tick.number = tick,
            "region opened"
        ),
        Change::Closed(k) => tracing::debug!(
            minecraft.world.id = %world,
            minecraft.world.region.id = %k,
            minecraft.tick.number = tick,
            "region closed"
        ),
        Change::Merged { into, from } => tracing::info!(
            minecraft.world.id = %world,
            minecraft.world.region.into = %into,
            minecraft.world.region.from = %list(from.iter()),
            minecraft.tick.number = tick,
            "regions merged"
        ),
        Change::Split { from, into } => tracing::info!(
            minecraft.world.id = %world,
            minecraft.world.region.from = %from,
            minecraft.world.region.into = %list(into.iter().map(|(k, _)| k)),
            minecraft.tick.number = tick,
            "region split"
        ),
    }
}

fn list<'a>(keys: impl Iterator<Item = &'a RegionKey>) -> String {
    let keys: Vec<String> = keys.map(ToString::to_string).collect();
    keys.join(",")
}
