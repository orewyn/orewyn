//! What is in the air: thrown snowballs, ice balls, eggs, ender pearls, potions, bottles o'
//! enchanting and wind charges, fireballs, dragon fireballs, wither skulls, shulker bullets, firework rockets, the arrows of bows and crossbows, tridents
//! and the bobbers of fishing rods
//! ([ADR-0398](../../../../docs/adr/ADR-0398-projectiles-fly-in-the-kernel.md)). Each is an entity
//! of [`crate::kernel::entities`] with a [`Shot`] part, so clients see it through entity
//! tracking. [`Flight`] is the one engine that every kind flies by.
//!
//! All but the bobbers are saved with their chunk (module `saving`).
//!
//! `ponytail:` water currents do not push them and portals do not take them. Only players are
//! hurt; a mob only stops what hits it, until mobs have health (issue 207).

mod affect;
mod airborne;
mod ammo;
mod arrow;
mod blocks;
mod bottle;
mod bow;
mod breath;
mod bullet;
mod channeling;
mod climb;
mod cloud;
mod cloud_plugins;
mod crossbow;
mod deflect;
mod dispensed;
mod enchanted;
mod fireball;
mod fishing;
mod flight;
mod gateway;
mod glider;
mod hit;
mod hurting;
mod impact;
mod launch;
mod loyalty;
mod numbers;
mod particles;
mod pickup;
mod potion;
mod riptide;
mod rocket;
mod rocket_burst;
mod saving;
mod seek;
mod shoot;
mod sound;
mod spawn;
mod step;
mod strike;
mod struck;
mod stuck;
mod targets;
mod throwback;
mod thrown;
mod trident;
mod volley;
mod wind;

pub(crate) use ammo::is_arrow;
pub(crate) use bow::Draw;
pub use dispensed::is_projectile;
pub use flight::Flight;
pub(crate) use impact::Impacted;
pub(crate) use step::Blocks;
pub use struck::{Hit, Struck};
pub(crate) use targets::mob_box;
pub(crate) use thrown::Thrown;

mod split;
use std::collections::BTreeMap;

use crate::kernel::combat::Potion;
use crate::kernel::numbered::Numbered;
use crate::kernel::store::EntityId;
use crate::model::item::ItemStack;

/// The part of an entity that flies.
#[derive(Debug, Clone)]
pub(crate) struct Shot {
    kind: Thrown,
    flight: Flight,
    owner: Option<EntityId>,
    /// The player who threw it, who may leave and come back.
    thrower: Option<uuid::Uuid>,
    /// It has been clear of its thrower, whom it can hit from then on.
    left_owner: bool,
    /// Ticks of flight before a hit can turn it.
    calm: u8,
    pub(crate) arrow: Option<Arrow>,
    rocket: Option<rocket::Rocket>,
    /// The way of a shulker bullet that has a target.
    seek: Option<Box<seek::Seek>>,
    /// What a thrown potion or a tipped arrow does, read off the item when it was thrown.
    potion: Option<Box<Potion>>,
    /// What plugins have to do with its hit.
    wait: impact::Wait,
    /// The end gateway that an ender pearl went through.
    gateway: gateway::Passage,
}

/// What only arrows and tridents keep: what stays in a block and can be picked up.
#[derive(Debug, Clone, Default)]
pub(crate) struct Arrow {
    /// What picking it up gives; `None` for one that only a creative player picks up.
    item: Option<ItemStack>,
    /// The tipped arrow that it was shot as, which is saved where `item` is none.
    tipped: Option<ItemStack>,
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
    /// The types of what it has killed, kept for one that pierces.
    pub(crate) killed: Vec<String>,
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
    made: Numbered,
    /// The last move of each player: the tick, the way and whether it ended on the ground.
    moves: BTreeMap<EntityId, (u64, [f64; 3], bool)>,
    /// The bows that are drawn.
    draws: crate::kernel::tracked::Tracked<Draw>,
    /// The area effect clouds that lingering potions left.
    clouds: BTreeMap<EntityId, cloud::Cloud>,
    /// The players who spin with a Riptide trident, with the tick at which each stops.
    spins: BTreeMap<EntityId, u64>,
    /// The fishing bobber of each player who has cast a rod.
    bobbers: BTreeMap<EntityId, fishing::Bobber>,
}

impl Shot {
    /// The stack that picking it up gives.
    pub(crate) fn item(&self) -> Option<&ItemStack> {
        self.arrow.as_ref()?.item.as_ref()
    }
}

impl Projectiles {
    /// The players whose row was handed out to be changed.
    pub(crate) fn take_touched(&mut self, into: &mut std::collections::BTreeSet<EntityId>) {
        self.draws.take_touched(into);
    }

    pub(crate) fn forget(&mut self, player: EntityId) {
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
