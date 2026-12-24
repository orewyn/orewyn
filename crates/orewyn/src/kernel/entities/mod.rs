//! The entities of each world that are no player, falling block or NPC
//! ([ADR 0665](../../../../docs/adr/0665-tracking-in-the-tick.md)). Each is a store entity; what
//! tracking reads of it is kept here.
//!
//! Dropped items and experience orbs move by [`crate::drops`], and mobs that walk by
//! `vanilla:physics` ([ADR i0206](../../../../docs/adr/i0206-living-entities-on-physics.md)).
//!
//! `ponytail:` the caller moves the others, and none is saved with its chunk. Upgrade path:
//! entity files (issue 191).

mod apply;
mod grids;
mod living;
mod op;
mod walkers;

use std::collections::BTreeMap;

use crate::model::Metadata;
pub(crate) use grids::Grids;
pub use living::walker;
pub use op::EntityOp;
use orewyn_shared::world::physics::Mover;
use uuid::Uuid;

use crate::kernel::drops::Loose;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;

/// One entity.
#[derive(Debug, Clone)]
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
    /// What physics keeps of a mob that walks.
    pub living: Option<Box<Mover>>,
}

/// Every such entity, and what changed about the rides.
#[derive(Debug, Default)]
pub(crate) struct Entities {
    pub all: BTreeMap<EntityId, Entity>,
    by_uuid: BTreeMap<Uuid, EntityId>,
    /// The vehicles whose riders changed since the last tracking.
    pub rides_changed: Vec<EntityId>,
    /// What is kept about the loose items and orbs among them.
    pub drops: crate::kernel::drops::Drops,
}

impl Entities {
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
