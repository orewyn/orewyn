//! `vanilla:mobs/creeper`, as `Creeper` of 26.4.1. The fuse counts in its mind; the
//! explosion and the flint and steel are the kernel's.
//!
//! `ponytail:` no `LeapAtTargetGoal`, and no cloud of its own effects after the explosion.
//! Upgrade path: issue 1287's leap, and the clouds of lingering potions.

use super::behaviour::{Animal, Hostile};

pub(super) const CREEPER: Animal = Animal {
    health: Some(20.0),
    fights: None,
    flight: None,
    panic: 1.0,
    speed: 0.25,
    stroll: 0.8,
    tempt: 1.0,
    tamed_by: None,
    follow_parent: 1.0,
    feeds: &[],
    food: &[],
    grazes: false,
    lays: false,
    hare: None,
    hostile: Some(Hostile {
        sight: 16.0,
        flee: 1.2,
    }),
    hive: false,
    curls: false,
};
