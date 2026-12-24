//! The entities of each world that are no player, falling block or NPC
//! ([ADR 0665](../../../../docs/adr/0665-tracking-in-the-tick.md)). Each is a store entity; what
//! tracking reads of it is kept here.
//!
//! `ponytail:` the caller moves them: there is no physics for them yet, and they are not saved
//! with their chunk. Upgrade path: the item entities, entity files and physics of 0.3.0.

mod apply;
mod grids;

use std::collections::BTreeMap;

use crate::model::Metadata;
pub use apply::EntityOp;
pub(crate) use grids::Grids;
use uuid::Uuid;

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
}

/// Every such entity, and what changed about the rides.
#[derive(Debug, Default)]
pub(crate) struct Entities {
    pub all: BTreeMap<EntityId, Entity>,
    by_uuid: BTreeMap<Uuid, EntityId>,
    /// The vehicles whose riders changed since the last tracking.
    pub rides_changed: Vec<EntityId>,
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
