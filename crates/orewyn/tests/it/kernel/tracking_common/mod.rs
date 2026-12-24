//! Entities and watchers for the tracking tests.

use orewyn::kernel::EntityId;
use orewyn::kernel::entity_tracking::{EntityKind, Flags, Tracked, Watcher};

/// An entity of the named kind at rest on the ground.
pub fn entity(id: u64, kind: &str, position: [f64; 3]) -> Tracked {
    Tracked {
        id: EntityId(id),
        kind: EntityKind::by_name(kind).unwrap(),
        position,
        yaw: 0.0,
        pitch: 0.0,
        head_yaw: 0.0,
        velocity: [0.0; 3],
        passenger_range: 0,
        flags: Flags::ON_GROUND,
    }
}

/// A watcher with a view distance of 10 chunks.
pub fn watcher(id: u64, position: [f64; 3]) -> Watcher {
    Watcher {
        id: EntityId(id),
        position,
        view_distance: 10,
    }
}
