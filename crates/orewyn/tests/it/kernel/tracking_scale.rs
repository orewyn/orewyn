//! The cost of visibility grows with what watchers can see, not with the
//! product of players and entities. The measure is the pairs examined, so it
//! is the same on every machine; `benches/tracking.rs` measures the time.

#![allow(clippy::unwrap_used, reason = "a test fails by panicking")]

use crate::kernel::tracking_common;

use orewyn::kernel::entity_tracking::{Tracked, Tracker};
use tracking_common::{entity, watcher};

/// `patches` separate places, each with one watcher and `each` items.
fn examined(patches: u64, each: u64) -> u64 {
    let at = |p: u64| f64::from(u32::try_from(p).unwrap()) * 1000.0;
    let entities: Vec<Tracked> = (0..patches * each)
        .map(|i| entity(i + 1, "item", [at(i / each), 0.0, 0.0]))
        .collect();
    let watchers: Vec<_> = (0..patches)
        .map(|p| watcher(1_000_000 + p, [at(p), 0.0, 0.0]))
        .collect();
    Tracker::default().tick(&entities, &watchers).examined()
}

#[test]
fn spread_entities_cost_in_proportion_to_their_number() {
    let small = examined(4, 50);
    assert_eq!(small, 4 * 50, "each watcher tests only its own patch");
    assert_eq!(examined(64, 50), 16 * small);
}

#[test]
fn a_cluster_costs_in_proportion_to_its_size() {
    assert_eq!(examined(1, 10_000), 10 * examined(1, 1_000));
}
