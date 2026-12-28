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
    panic: 1.5,
    speed: 0.3,
    tamed_by: Some("minecraft:bone"),
    ..Animal::PLAIN
};
