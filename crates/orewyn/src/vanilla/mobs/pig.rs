//! `vanilla:mobs/pig`, as `Pig` of 26.4.1.

use super::behaviour::Animal;

pub(super) const PIG: Animal = Animal {
    health: Some(10.0),
    fights: None,
    flight: None,
    panic: 1.25,
    speed: 0.25,
    stroll: 1.0,
    tempt: 1.2,
    tamed_by: None,
    hive: false,
    curls: false,
    follow_parent: 1.1,
    feeds: &["minecraft:carrot", "minecraft:potato", "minecraft:beetroot"],
    food: &[
        "minecraft:carrot",
        "minecraft:potato",
        "minecraft:beetroot",
        "minecraft:carrot_on_a_stick",
    ],
    grazes: false,
    lays: false,
    hare: None,
    hostile: None,
};
