//! `vanilla:mobs/sheep`, as `Sheep` of 26.4.1.

use super::behaviour::Animal;

pub(super) const SHEEP: Animal = Animal {
    health: Some(8.0),
    fights: None,
    flight: None,
    panic: 1.25,
    speed: 0.23,
    stroll: 1.0,
    tempt: 1.1,
    tamed_by: None,
    hive: false,
    curls: false,
    follow_parent: 1.1,
    feeds: &["minecraft:wheat"],
    food: &["minecraft:wheat"],
    grazes: true,
    lays: false,
    hare: None,
    hostile: None,
};
