//! `vanilla:mobs/cow`, as `AbstractCow` of 26.4.1. A mooshroom is a cow to all it does here,
//! and so is a goat, as `Goat` and `GoatAi`: what sets it apart, its scream and its horns, is
//! the kernel's.
//!
//! `ponytail:` a goat has no ram, long jump or dropped horn, and the goals of a mind in place
//! of the brain of vanilla. Upgrade path: mobs that hit and jump.

use super::behaviour::Animal;

pub(super) const COW: Animal = Animal {
    health: Some(10.0),
    panic: 2.0,
    speed: 0.2,
    tempt: 1.25,
    follow_parent: 1.25,
    feeds: &["minecraft:wheat"],
    food: &["minecraft:wheat"],
    ..Animal::PLAIN
};
