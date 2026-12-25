//! `vanilla:mobs/rabbit`, as `Rabbit` of 26.4.1: it hops, and runs from players who are not
//! in creative mode unless they hold its food.
//!
//! `ponytail:` it does not raid carrot crops, runs from no wolf or monster, there is no
//! killer bunny, a hop gets no push forwards as it leaves the ground, so it is a little
//! shorter than vanilla's, and each rabbit of a group draws its own coat. Upgrade path: the block changes of mobs, the other kinds as peers, and
//! mobs that attack, the push in the physics, and the data of a spawn group.

use super::behaviour::{Animal, Hare};

/// The items of the `rabbit_food` tag.
const FOOD: &[&str] = &[
    "minecraft:carrot",
    "minecraft:golden_carrot",
    "minecraft:dandelion",
];

pub(super) const RABBIT: Animal = Animal {
    health: Some(3.0),
    flight: None,
    panic: 2.2,
    speed: 0.3,
    stroll: 0.6,
    tempt: 1.0,
    follow_parent: 1.0,
    feeds: FOOD,
    food: FOOD,
    lays: false,
    grazes: false,
    hive: false,
    fights: None,
    curls: false,
    hare: Some(Hare {
        flee: 2.2,
        breed: 0.8,
        look: 10.0,
    }),
    hostile: None,
    tamed_by: None,
};
