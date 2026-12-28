//! `vanilla:mobs/armadillo`, as `Armadillo` and `ArmadilloAi` of 26.4.1. It rolls up when
//! scared and sheds a scute now and then.
//!
//! `ponytail:` the goals of a mind in place of the brain of vanilla, and no time of the next
//! scute is saved. Upgrade path: a brain, and `scute_time` in the saved state.

use super::behaviour::Animal;

pub(super) const ARMADILLO: Animal = Animal {
    health: Some(12.0),
    panic: 2.0,
    speed: 0.14,
    tempt: 1.25,
    follow_parent: 1.25,
    feeds: &["minecraft:spider_eye"],
    food: &["minecraft:spider_eye"],
    lays: true,
    curls: true,
    ..Animal::PLAIN
};
