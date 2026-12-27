//! `vanilla:mobs/slime` and `vanilla:mobs/magma_cube`, as `Slime` and `MagmaCube` of 26.4.1.
//! Their mind is [`super::behaviour::CubeMind`]; what follows from their size, and how they
//! split, is the kernel's.

use orewyn_shared::world::mobs::Monster;

pub(super) const MAGMA: &str = "magma_cube";
pub(super) const CUBES: [&str; 2] = ["slime", MAGMA];

/// The health and damage of the smallest one.
pub(super) const HEALTH: f32 = 1.0;
pub(super) const DAMAGE: f32 = 1.0;

pub(super) const MONSTER: Monster = Monster {
    follow_range: 16.0,
    armor: 0.0,
    experience: [1, 1],
    undead: false,
    burns: false,
    alerts: false,
};
