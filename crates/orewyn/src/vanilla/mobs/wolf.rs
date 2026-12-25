//! `vanilla:mobs/wolf`, as `Wolf` of 26.4.1: a bone tames it, and a tamed one sits or
//! follows its owner. It turns on whoever hurts it, with the wolves near it.
//!
//! `ponytail:` it fights for nobody else; no breeding, begging, healing by meat or dyeing
//! of its collar, and it looks at players from 6 blocks and not 8. Upgrade path: issues 212
//! and 213.

use super::behaviour::{Animal, Fights};

pub(super) const WOLF: Animal = Animal {
    health: Some(8.0),
    fights: Some(Fights {
        damage: 4.0,
        tamed_health: 40.0,
    }),
    flight: None,
    panic: 1.5,
    speed: 0.3,
    stroll: 1.0,
    tempt: 1.0,
    follow_parent: 1.0,
    feeds: &[],
    food: &[],
    tamed_by: Some("minecraft:bone"),
    hive: false,
    curls: false,
    grazes: false,
    lays: false,
    hare: None,
    hostile: None,
};
