//! The entities of each world that are no player, falling block or NPC
//! ([ADR 0665](../../../../docs/adr/0665-tracking-in-the-tick.md)). Each is a store entity; what
//! tracking reads of it is kept here.
//!
//! Dropped items and experience orbs move by [`crate::drops`], and mobs that walk by
//! `vanilla:physics` ([ADR i0206](../../../../docs/adr/i0206-living-entities-on-physics.md)).
//!
//! All are saved with their chunk (module `saving`).
//!
//! `ponytail:` the caller moves the others.

mod anger;
mod apply;
mod breeding;
mod bucket;
mod clicks;
mod eggs;
mod gear;
mod goats;
mod grazing;
mod grids;
mod handwork;
mod hopping;
mod hunting;
mod laying;
mod leash;
mod living;
mod native;
mod noticed;
mod op;
mod plugins;
mod saving;
mod shearing;
pub(crate) mod sizes;
mod spawning;
mod sunburn;
mod taming;
mod using;
mod values;
mod walkers;
pub(crate) mod wounds;
mod zombies;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use crate::model::Metadata;
use crate::model::item::Gear;
pub(crate) use grids::Grids;
pub use living::walker;
pub use op::EntityOp;
use orewyn_shared::world::SavedEntity;
use orewyn_shared::world::mobs::{Life, MobMind, Tame};
use orewyn_shared::world::physics::Mover;
use orewyn_shared::world::spawning::Category;
pub(crate) use plugins::{REMOVED, SPAWNED};
pub(crate) use sizes::{living_size, target_size};
use uuid::Uuid;
pub(crate) use zombies::Doors;

use crate::kernel::drops::Loose;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::worlds::EntityKey;

/// One entity.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts, not a state"
)]
pub(crate) struct Entity {
    pub world: String,
    pub uuid: Uuid,
    pub kind: EntityKind,
    /// The extra number of its spawn packet.
    pub data: i32,
    pub position: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    pub velocity: [f64; 3],
    pub on_ground: bool,
    /// The values that differ from the defaults of its type.
    pub metadata: Vec<Metadata>,
    /// The indices of the values that changed since the last tracking.
    pub changed: Vec<u8>,
    /// Whether the velocity is to be sent whatever the interval says.
    pub pushed: bool,
    pub vehicle: Option<EntityId>,
    /// In seat order.
    pub riders: Vec<EntityId>,
    /// What moves and picks up an item or an orb that lies loose.
    pub loose: Option<Loose>,
    /// The plugin's name for it, when a plugin spawned it.
    pub owner: Option<EntityKey>,
    /// What plugins store on it, as `host:data` answers it.
    pub values: Vec<u8>,
    /// What flies, when it was thrown.
    pub shot: Option<Box<crate::kernel::projectiles::Shot>>,
    /// What physics keeps of a mob that walks.
    pub living: Option<Box<Mover>>,
    /// What the spawn cycle keeps of a mob that it spawned.
    pub natural: Option<Natural>,
    /// What it holds and wears; `None` for a mob that neither does nor picks up.
    pub gear: Option<Box<Gear>>,
    /// What storage gave that the kernel does not run, to be written back.
    pub kept: Option<Box<Kept>>,
    /// The outside spawned or steers it, so it has no mind of its own.
    pub steered: bool,
    /// The head yaw in degrees of a mob that turns its head apart from its body.
    pub head: Option<f32>,
    /// The age and love of an animal.
    pub life: Life,
    /// Who tamed it, and whether it sits.
    pub tame: Option<Tame>,
    /// What hits left of it.
    pub wounds: wounds::Wounds,
    /// Whom it is angry at.
    pub anger: Option<anger::Anger>,
    /// A zombie that breaks wooden doors in a hard world.
    ///
    /// `ponytail:` not saved, as no vanilla tag of a mob is yet. Upgrade path: `CanBreakDoors`.
    pub breaks_doors: bool,
    /// The player whose food made it fall in love.
    pub lover: Option<EntityId>,
    /// Who holds its leash: a player, or a knot of [`Entities::knots`].
    ///
    /// `ponytail:` only the fence of a knot is saved: a leash that a player holds is gone
    /// after a crash. Upgrade path: the holder's UUID, as vanilla keeps it.
    pub leash: Option<EntityId>,
}

/// The part of a loaded entity that the kernel only keeps.
#[derive(Debug, Clone, Default)]
pub(crate) struct Kept {
    /// The entity as network NBT.
    pub nbt: Vec<u8>,
    /// The riders that the kernel does not run.
    pub passengers: Vec<SavedEntity>,
}

/// A mob that the spawn cycle spawned: it counts towards the caps and may despawn. Those
/// that plugins and operators spawn by a call or a command stay.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Natural {
    pub width: f64,
    pub height: f64,
    /// The category of a plugin mob; `None` takes the one of its type.
    pub category: Option<Category>,
    /// Ticks since it spawned, while its place was simulated.
    pub age: u32,
    /// Ticks since a player was last near.
    pub idle: u32,
}

impl Entity {
    /// Sets values of its synchronised data, which the next tracking sends.
    pub(crate) fn describe(&mut self, metadata: Vec<Metadata>) {
        for (index, value) in metadata {
            self.metadata.retain(|(i, _)| *i != index);
            self.metadata.push((index, value));
            self.changed.push(index);
        }
    }

    /// An entity at rest, with the defaults of its type.
    pub(crate) fn new(world: String, uuid: Uuid, kind: EntityKind, position: [f64; 3]) -> Self {
        Self {
            world,
            uuid,
            kind,
            data: 0,
            position,
            rotation: [0.0; 2],
            velocity: [0.0; 3],
            on_ground: false,
            metadata: Vec::new(),
            changed: Vec::new(),
            pushed: false,
            vehicle: None,
            riders: Vec::new(),
            loose: None,
            shot: None,
            owner: None,
            values: Vec::new(),
            living: kind
                .info()
                .and_then(|k| walker(k.name, position))
                .map(Box::new),
            natural: None,
            gear: None,
            kept: None,
            head: None,
            steered: false,
            life: Life::default(),
            tame: None,
            wounds: wounds::Wounds::default(),
            lover: None,
            anger: None,
            breaks_doors: false,
            leash: None,
        }
    }
}

/// Every such entity, and what changed about the rides.
#[derive(Debug, Default)]
pub(crate) struct Entities {
    pub all: BTreeMap<EntityId, Entity>,
    /// The minds of the vanilla mobs that act.
    pub minds: Mutex<BTreeMap<EntityId, Box<dyn MobMind>>>,
    by_uuid: BTreeMap<Uuid, EntityId>,
    /// Those that plugins spawned, by their names for them.
    pub owned: BTreeMap<EntityKey, EntityId>,
    /// Whether plugins read any of them now.
    pub published: bool,
    /// The vehicles whose riders changed since the last tracking.
    pub rides_changed: Vec<EntityId>,
    /// Who sits on which vehicle that is no entity here, such as a boat.
    pub riding: crate::kernel::riding::Riding,
    /// The leash knots that players tied; each goes when nothing is tied to it.
    pub knots: BTreeSet<EntityId>,
    /// The mobs whose leash changed since the last tracking.
    pub leashes_changed: BTreeSet<EntityId>,
    /// The doors that monsters are breaking.
    pub doors: Doors,
    /// What is kept about the loose items and orbs among them.
    pub drops: crate::kernel::drops::Drops,
}

impl Entities {
    /// An entity by its UUID.
    pub(crate) fn find(&self, uuid: Uuid) -> Option<(EntityId, &Entity)> {
        let &id = self.by_uuid.get(&uuid)?;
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
