//! `vanilla:mobs/bee`, as `Bee` of 26.4.1.
//!
//! `ponytail:` it does not sting back, does not grow crops, and a wither rose that it is
//! fed does not wither it. Upgrade path: issue 810.

use super::behaviour::Animal;

/// The items of the tag `#minecraft:bee_food`.
const FLOWERS: &[&str] = &[
    "minecraft:dandelion",
    "minecraft:open_eyeblossom",
    "minecraft:poppy",
    "minecraft:blue_orchid",
    "minecraft:allium",
    "minecraft:azure_bluet",
    "minecraft:red_tulip",
    "minecraft:orange_tulip",
    "minecraft:white_tulip",
    "minecraft:pink_tulip",
    "minecraft:oxeye_daisy",
    "minecraft:cornflower",
    "minecraft:lily_of_the_valley",
    "minecraft:wither_rose",
    "minecraft:torchflower",
    "minecraft:sunflower",
    "minecraft:lilac",
    "minecraft:peony",
    "minecraft:rose_bush",
    "minecraft:pitcher_plant",
    "minecraft:flowering_azalea_leaves",
    "minecraft:flowering_azalea",
    "minecraft:mangrove_propagule",
    "minecraft:cherry_leaves",
    "minecraft:pink_petals",
    "minecraft:wildflowers",
    "minecraft:chorus_flower",
    "minecraft:spore_blossom",
    "minecraft:cactus_flower",
];

pub(super) const BEE: Animal = Animal {
    health: Some(10.0),
    fights: None,
    flight: Some(0.6),
    panic: 1.0,
    speed: 0.3,
    stroll: 1.0,
    tempt: 1.25,
    follow_parent: 1.25,
    food: FLOWERS,
    feeds: FLOWERS,
    tamed_by: None,
    hive: true,
    curls: false,
    grazes: false,
    lays: false,
    hare: None,
    hostile: None,
};
