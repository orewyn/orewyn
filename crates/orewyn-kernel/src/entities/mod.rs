//! The entities of each world that are no player, falling block or NPC
//! ([ADR-0239](../../../../docs/adr/ADR-0239-tracking-in-the-tick.md)). Each is a store entity; what
//! tracking reads of it is kept here.
//!
//! Dropped items and experience orbs move by [`crate::drops`], and mobs that walk by
//! `vanilla:physics` ([ADR-0274](../../../../docs/adr/ADR-0274-living-entities-on-physics.md)).
//!
//! All are saved with their chunk (module `saving`). `ponytail:` the caller moves the others.

pub(crate) mod act;
mod anger;
mod apply;
mod attributes;
mod babies;
mod body;
mod breeding;
mod bucket;
pub(crate) mod camel;
mod clicked;
mod clicks;
mod convert;
mod cubes;
mod curling;
mod deeds;
mod dispensed;
pub(crate) mod dragon;
pub(crate) use dispensed::worn_slot;
mod duplicating;
mod eggs;
mod feeding;
mod gear;
mod goats;
mod gravity;
mod grazing;
mod handwork;
mod hopping;
mod hunting;
mod igniting;
mod laying;
pub(crate) mod leash;
mod living;
mod mannequin;
mod mounting;
mod naming;
mod native;
mod noticed;
mod offspring;
mod op;
mod owned;
pub(crate) use owned::Owned;
pub(crate) mod outfit;
mod parts;
mod pet_armor;
mod plugins;
mod points;
mod rules;
pub(crate) mod saving;
mod shear_yield;
mod split;
use shear_yield::fleece;
mod shearing;
mod shulker;
pub mod sizes;
mod snip;
pub(crate) mod spawning;
mod summon;
mod sunburn;
pub(crate) mod table;
pub(crate) mod tags;
mod taming;
mod trading;
mod turning_away;
mod using;
mod values;
mod walkers;
pub(crate) mod wounds;
mod zombies;

use std::collections::{BTreeMap, BTreeSet};

pub use act::{Act, LeashAct, Origin};
pub(crate) use cubes::Cube;
pub use deeds::EntityDeed;
pub(crate) use gravity::Gravity;
pub use living::walker;
pub use op::EntityOp;
pub(crate) use parts::{Kept, Natural};
pub(crate) use plugins::{REMOVED, SPAWNED};
pub use sizes::living_size;
pub(crate) use sizes::{eye_height, kind_size, living_eyes, target_size};
pub use table::MeasuredEntities;
pub(crate) use table::{Entity, Role};
use uuid::Uuid;
pub(crate) use zombies::Doors;

use crate::kernel::store::EntityId;
use crate::kernel::tick::pool::Pace;

/// The [`Pace`] of each step of the mobs that runs on the workers.
#[derive(Debug, Default)]
pub(crate) struct Paces {
    pub living: Pace,
    pub minds: Pace,
    pub sight: Pace,
}

/// Every such entity, and what changed about the rides.
#[derive(Debug, Default)]
pub(crate) struct Entities {
    pub all: table::Tables,
    /// The tags of these and of the players.
    pub tags: tags::Tags,
    /// The clicks that the minds of a plugin have not answered yet.
    pub(crate) clicks: BTreeMap<EntityId, clicked::Clicked>,
    /// The note blocks of each world that played since the minds of a plugin last chose.
    pub(crate) notes: BTreeMap<String, Vec<[i32; 3]>>,
    /// The tick of the last shot of each mob that shot.
    pub(crate) shots: BTreeMap<EntityId, u64>,
    /// Those that plugins spawned, by their names for them.
    pub owned: Owned,
    /// What one mob of each step on the workers cost so far.
    pub paces: Paces,
    /// The vehicles whose riders changed since the last tracking.
    pub rides_changed: Vec<EntityId>,
    /// Who sits on which vehicle that is no entity here, such as a boat.
    pub riding: crate::kernel::riding::Riding,
    /// The leash knots that players tied; each goes when nothing is tied to it.
    pub knots: BTreeSet<EntityId>,
    /// The mobs whose leash changed since the last tracking.
    pub leashes_changed: BTreeSet<EntityId>,
    /// Those whose saved holder has not loaded yet.
    pub(crate) awaited: BTreeMap<EntityId, leash::Awaited>,
    /// The lengths that plugins gave leashes, by what hangs on them.
    pub(crate) leash_lengths: BTreeMap<EntityId, leash::Lengths>,
    /// The doors that monsters are breaking.
    pub doors: Doors,
    /// What is kept about the loose items and orbs among them.
    pub drops: crate::kernel::drops::Drops,
    /// The entities that appeared and that no plugin can name yet.
    pub(crate) spawned: Vec<crate::kernel::reads::Spawned>,
}

impl Entities {
    /// An entity by its UUID.
    pub(crate) fn find(&self, uuid: Uuid) -> Option<(EntityId, &Entity)> {
        let id = self.all.id_of(uuid)?;
        Some((id, self.all.get(&id)?))
    }

    /// The largest tracking range among the direct and indirect riders of an entity, in chunks.
    pub(crate) fn rider_range(&self, id: EntityId) -> u16 {
        let riders = self.all.get(&id).map_or(&[][..], |e| &e.riders);
        riders
            .iter()
            .map(|&r| {
                let own = self.all.get(&r).and_then(|e| e.kind.info());
                own.map_or(0, |k| k.range).max(self.rider_range(r))
            })
            .max()
            .unwrap_or(0)
    }
}
pub(crate) use plugins::event_entity;
pub(crate) use wounds::{Blaster, Dying, Fallen};
