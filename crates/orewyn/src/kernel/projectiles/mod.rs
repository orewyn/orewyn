//! Thrown things in the air: snowballs, eggs and ender pearls
//! ([ADR i0642](../../../../docs/adr/i0642-projectiles-fly-in-the-kernel.md)). Each is an entity
//! of [`crate::kernel::entities`] with a [`Shot`] part, so clients see it through entity
//! tracking. [`Flight`] is the one engine that every kind flies by.
//!
//! `ponytail:` not saved, so a stop loses what is in the air; upgrade path: the entity files of
//! issue 191. Water currents do not push them and portals do not take them. Only players are
//! hurt; a mob only stops what hits it, until mobs have health (issue 207).

mod flight;
mod hit;
mod launch;
mod step;

pub use flight::{Flight, Hit, SIZE};

use std::collections::BTreeMap;

use crate::kernel::store::EntityId;

/// What a thrown thing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Thrown {
    Snowball,
    Egg,
    EnderPearl,
}

impl Thrown {
    /// The thing that a player throws with an item.
    fn of_item(item: &str) -> Option<Self> {
        match item {
            "minecraft:snowball" => Some(Self::Snowball),
            "minecraft:egg" => Some(Self::Egg),
            "minecraft:ender_pearl" => Some(Self::EnderPearl),
            _ => None,
        }
    }

    /// Its entity type, without `minecraft:`.
    const fn entity(self) -> &'static str {
        match self {
            Self::Snowball => "snowball",
            Self::Egg => "egg",
            Self::EnderPearl => "ender_pearl",
        }
    }

    /// Ticks before the same player can throw one again: the item's `use_cooldown`.
    const fn cooldown(self) -> u64 {
        match self {
            Self::EnderPearl => 20,
            Self::Snowball | Self::Egg => 0,
        }
    }

    const fn throw_sound(self) -> &'static str {
        match self {
            Self::Snowball => "entity.snowball.throw",
            Self::Egg => "entity.egg.throw",
            Self::EnderPearl => "entity.ender_pearl.throw",
        }
    }
}

/// The part of an entity that flies.
#[derive(Debug, Clone)]
pub(crate) struct Shot {
    kind: Thrown,
    flight: Flight,
    owner: Option<EntityId>,
    /// It has been clear of its thrower, whom it can hit from then on.
    left_owner: bool,
}

/// What the kernel keeps about thrown things between ticks.
#[derive(Debug, Default)]
pub(crate) struct Projectiles {
    /// How many were thrown, which numbers them.
    made: u64,
    /// The tick from which each player may throw the next of a kind with a cooldown.
    ready: BTreeMap<EntityId, u64>,
    /// The last move of each player: the tick, the way and whether it ended on the ground.
    moves: BTreeMap<EntityId, (u64, [f64; 3], bool)>,
}

impl Projectiles {
    pub(crate) fn forget(&mut self, player: EntityId) {
        self.ready.remove(&player);
        self.moves.remove(&player);
    }

    /// Follows the moves of players, whose speed a throw takes on.
    pub(crate) fn moved(
        &mut self,
        player: EntityId,
        tick: u64,
        from: [f64; 3],
        to: [f64; 3],
        ground: bool,
    ) {
        let way = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        self.moves.insert(player, (tick, way, ground));
    }

    /// The speed that the thrower gives: its last move, when it is still moving.
    fn inherited(&self, player: EntityId, tick: u64) -> [f64; 3] {
        match self.moves.get(&player) {
            Some(&(at, [x, y, z], ground)) if at + 1 >= tick => {
                [x, if ground { 0.0 } else { y }, z]
            }
            _ => [0.0; 3],
        }
    }
}
