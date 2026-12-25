//! `vanilla:mobs/pig`, as `Pig` of 26.4.1.

use super::behaviour::Animal;

pub(super) const PIG: Animal = Animal {
    speed: 0.25,
    stroll: 1.0,
    tempt: 1.2,
    food: &[
        "minecraft:carrot",
        "minecraft:potato",
        "minecraft:beetroot",
        "minecraft:carrot_on_a_stick",
    ],
};
