//! `vanilla:mobs/sheep`, as `Sheep` of 26.4.1.

use super::behaviour::Animal;

pub(super) const SHEEP: Animal = Animal {
    health: 8.0,
    panic: 1.25,
    speed: 0.23,
    stroll: 1.0,
    tempt: 1.1,
    follow_parent: 1.1,
    feeds: &["minecraft:wheat"],
    food: &["minecraft:wheat"],
    grazes: true,
};
