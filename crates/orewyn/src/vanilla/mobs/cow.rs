//! `vanilla:mobs/cow`, as `AbstractCow` of 26.4.1.

use super::behaviour::Animal;

pub(super) const COW: Animal = Animal {
    health: Some(10.0),
    fights: None,
    flight: None,
    panic: 2.0,
    speed: 0.2,
    stroll: 1.0,
    tempt: 1.25,
    tamed_by: None,
    hive: false,
    curls: false,
    follow_parent: 1.25,
    feeds: &["minecraft:wheat"],
    food: &["minecraft:wheat"],
    grazes: false,
    lays: false,
    hare: None,
    hostile: None,
};
