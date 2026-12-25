//! `vanilla:mobs/goat`, as `Goat` and `GoatAi` of 26.4.1. What sets a goat apart, its scream
//! and its horns, is the kernel's.
//!
//! `ponytail:` no ram, long jump or dropped horn, and the goals of a mind in place of the
//! brain of vanilla. Upgrade path: mobs that hit and jump.

use super::behaviour::Animal;

pub(super) const GOAT: Animal = Animal {
    health: Some(10.0),
    fights: None,
    flight: None,
    panic: 2.0,
    speed: 0.2,
    stroll: 1.0,
    tempt: 1.25,
    tamed_by: None,
    follow_parent: 1.25,
    feeds: &["minecraft:wheat"],
    food: &["minecraft:wheat"],
    grazes: false,
    lays: false,
    hare: None,
    hostile: None,
    hive: false,
    curls: false,
};
