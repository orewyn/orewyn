//! `vanilla:mobs/chicken`, as `Chicken` of 26.4.1: it also lays eggs.
//!
//! `ponytail:` no chicken jockey, and the wait for the next egg is not saved, so it starts
//! anew after a restart. Upgrade path: `EggLayTime` with the saved animal.

use super::behaviour::Animal;

/// The items of the `chicken_food` tag.
const SEEDS: &[&str] = &[
    "minecraft:wheat_seeds",
    "minecraft:melon_seeds",
    "minecraft:pumpkin_seeds",
    "minecraft:beetroot_seeds",
    "minecraft:torchflower_seeds",
    "minecraft:pitcher_pod",
];

pub(super) const CHICKEN: Animal = Animal {
    health: Some(4.0),
    fights: None,
    flight: None,
    panic: 1.4,
    speed: 0.25,
    stroll: 1.0,
    tempt: 1.0,
    follow_parent: 1.1,
    feeds: SEEDS,
    food: SEEDS,
    lays: true,
    grazes: false,
    hare: None,
    hostile: None,
    tamed_by: None,
    hive: false,
    curls: false,
};
