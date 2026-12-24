//! What is in the air: thrown snowballs, eggs, ender pearls, potions and wind charges, firework
//! rockets, the arrows of bows and crossbows, and tridents
//! ([ADR i0642](../../../../docs/adr/i0642-projectiles-fly-in-the-kernel.md)). Each is an entity
//! of [`crate::kernel::entities`] with a [`Shot`] part, so clients see it through entity
//! tracking. [`Flight`] is the one engine that every kind flies by.
//!
//! `ponytail:` not saved, so a stop loses what is in the air; upgrade path: the entity files of
//! issue 191. Water currents do not push them and portals do not take them. Only players are
//! hurt; a mob only stops what hits it, until mobs have health (issue 207).

mod arrow;
mod bow;
mod channeling;
mod climb;
mod cloud;
mod crossbow;
mod dispensed;
mod enchanted;
mod flight;
mod glider;
mod hit;
mod launch;
mod loyalty;
mod numbers;
mod pickup;
mod potion;
mod riptide;
mod rocket;
mod rocket_burst;
mod sound;
mod step;
mod strike;
mod struck;
mod stuck;
mod trident;
mod wind;

pub use flight::Flight;
pub(crate) use step::Blocks;
pub use struck::{Hit, Struck};

use std::collections::BTreeMap;

use crate::kernel::combat::Potion;
use crate::kernel::store::EntityId;
use crate::model::item::ItemStack;

/// What a thrown thing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Thrown {
    Snowball,
    Egg,
    EnderPearl,
    Arrow,
    Trident,
    WindCharge,
    Rocket,
    SplashPotion,
    LingeringPotion,
}

impl Thrown {
    /// The thing that a player throws with an item.
    fn of_item(item: &str) -> Option<Self> {
        match item {
            "minecraft:snowball" => Some(Self::Snowball),
            "minecraft:egg" => Some(Self::Egg),
            "minecraft:ender_pearl" => Some(Self::EnderPearl),
            "minecraft:wind_charge" => Some(Self::WindCharge),
            "minecraft:splash_potion" => Some(Self::SplashPotion),
            "minecraft:lingering_potion" => Some(Self::LingeringPotion),
            _ => None,
        }
    }

    /// Its entity type, without `minecraft:`.
    const fn entity(self) -> &'static str {
        match self {
            Self::Snowball => "snowball",
            Self::Egg => "egg",
            Self::EnderPearl => "ender_pearl",
            Self::Arrow => "arrow",
            Self::Trident => "trident",
            Self::WindCharge => "wind_charge",
            Self::Rocket => "firework_rocket",
            Self::SplashPotion => "splash_potion",
            Self::LingeringPotion => "lingering_potion",
        }
    }

    /// Ticks before the same player can throw one again: the item's `use_cooldown`.
    const fn cooldown(self) -> u64 {
        match self {
            Self::EnderPearl => 20,
            Self::WindCharge => 10,
            Self::Snowball
            | Self::Egg
            | Self::Arrow
            | Self::Trident
            | Self::Rocket
            | Self::SplashPotion
            | Self::LingeringPotion => 0,
        }
    }

    const fn throw_sound(self) -> &'static str {
        match self {
            Self::Snowball => "entity.snowball.throw",
            Self::Egg => "entity.egg.throw",
            Self::EnderPearl => "entity.ender_pearl.throw",
            Self::Arrow => "entity.arrow.shoot",
            Self::Trident => "item.trident.throw",
            Self::WindCharge => "entity.wind_charge.throw",
            Self::Rocket => "item.crossbow.shoot",
            Self::SplashPotion => "entity.splash_potion.throw",
            Self::LingeringPotion => "entity.lingering_potion.throw",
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
    arrow: Option<Arrow>,
    rocket: Option<rocket::Rocket>,
    /// What a thrown potion does, read off the item when it was thrown.
    potion: Option<Box<Potion>>,
}

/// What only arrows and tridents keep: what stays in a block and can be picked up.
#[derive(Debug, Clone)]
pub(crate) struct Arrow {
    /// What picking it up gives; `None` for one that only a creative player picks up.
    item: Option<ItemStack>,
    /// Shot with a bow that was drawn to the end.
    critical: bool,
    /// Ticks that it has stuck in a block.
    stuck_for: u32,
    /// Ticks until it can be picked up after it stuck.
    shakes: u8,
    /// A trident that has done its damage, or stuck for a while: it hits nothing more.
    spent: bool,
    /// Shot from a crossbow, which its hit sounds of.
    crossbow: bool,
    enchanted: Enchanted,
}

/// What the enchantments of the weapon gave an arrow.
#[derive(Debug, Clone, Default)]
pub(crate) struct Enchanted {
    /// Added to the damage for each block of speed a tick.
    damage: f32,
    knockback: f32,
    burning: bool,
    /// The entities that it flies through.
    piercing: u8,
    /// Those that it has been through.
    passed: Vec<EntityId>,
    /// How fast a trident comes back; 0 for one that does not.
    loyalty: u8,
    /// It is on its way back.
    returning: bool,
    /// A trident that calls lightning in a thunderstorm.
    channeling: bool,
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
    /// The bows that are drawn.
    draws: BTreeMap<EntityId, bow::Draw>,
    /// The area effect clouds that lingering potions left.
    clouds: BTreeMap<EntityId, cloud::Cloud>,
    /// The players who spin with a Riptide trident, with the tick at which each stops.
    spins: BTreeMap<EntityId, u64>,
}

impl Projectiles {
    pub(crate) fn forget(&mut self, player: EntityId) {
        self.ready.remove(&player);
        self.spins.remove(&player);
        self.moves.remove(&player);
        self.lower_bow(player);
    }

    /// A player who dies lets the bow go without a shot.
    pub(crate) fn lower_bow(&mut self, player: EntityId) {
        self.draws.remove(&player);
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
