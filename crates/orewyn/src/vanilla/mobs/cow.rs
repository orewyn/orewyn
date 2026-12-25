//! `vanilla:mobs/cow`, as `AbstractCow` of 26.4.1.

use super::behaviour::Animal;

pub(super) const COW: Animal = Animal {
    speed: 0.2,
    stroll: 1.0,
    tempt: 1.25,
    food: &["minecraft:wheat"],
};
