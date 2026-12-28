//! `vanilla:mobs/zombie`, as `Zombie` of 26.4.1: it goes for players on sight, calls the
//! others when hurt, breaks wooden doors in a hard world and burns in daylight.
//!
//! `ponytail:` it goes for players only, is born with no armour, spawns no
//! reinforcements and drowns in no water; it looks at players from 6 blocks and not 8.
//! Upgrade path: issues 1285 and 1325, and villagers and golems as targets.

use orewyn_shared::world::mobs::Monster;

use super::behaviour::Hunter;

pub(super) const ZOMBIE: Hunter = Hunter {
    health: 20.0,
    damage: 3.0,
    speed: 0.23,
    // `SPEED_MODIFIER_BABY` adds half to the base speed.
    baby_speed: 1.5,
    monster: Monster {
        follow_range: 35.0,
        armor: 2.0,
        experience: [5, 12],
        undead: false,
        burns: true,
        alerts: true,
    },
};
