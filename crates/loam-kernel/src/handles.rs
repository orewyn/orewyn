//! Host handles: what plugins hold instead of entity IDs.

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use loam_contracts::{Handle, HandleCheck};

use crate::store::EntityId;

#[derive(Debug, Default)]
struct Table {
    /// The generation of each slot, and the entity it refers to now.
    slots: Vec<(u32, Option<EntityId>)>,
    free: Vec<u32>,
    by_entity: BTreeMap<EntityId, u32>,
}

/// The handle table, shared between the kernel thread and the registry.
#[derive(Debug, Clone, Default)]
pub struct SharedHandles(Arc<RwLock<Table>>);

impl SharedHandles {
    /// An empty table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The handle of an entity, issuing one the first time.
    #[must_use]
    pub fn ensure(&self, entity: EntityId) -> Handle {
        let Ok(mut t) = self.0.write() else {
            return Handle {
                slot: u32::MAX,
                generation: 0,
            };
        };
        if let Some(&slot) = t.by_entity.get(&entity) {
            let generation = t.slots.get(slot as usize).map_or(0, |s| s.0);
            return Handle { slot, generation };
        }
        let slot = t.free.pop().unwrap_or_else(|| {
            t.slots.push((0, None));
            u32::try_from(t.slots.len().saturating_sub(1)).unwrap_or(u32::MAX)
        });
        let mut generation = 0;
        if let Some(s) = t.slots.get_mut(slot as usize) {
            s.1 = Some(entity);
            generation = s.0;
        }
        t.by_entity.insert(entity, slot);
        Handle { slot, generation }
    }

    /// Ends the handle of an entity: old copies of it become stale.
    pub fn release(&self, entity: EntityId) {
        let Ok(mut t) = self.0.write() else { return };
        if let Some(slot) = t.by_entity.remove(&entity) {
            if let Some(s) = t.slots.get_mut(slot as usize) {
                s.0 = s.0.wrapping_add(1);
                s.1 = None;
            }
            t.free.push(slot);
        }
    }

    /// The entity of a live handle.
    #[must_use]
    pub fn resolve(&self, handle: Handle) -> Option<EntityId> {
        let t = self.0.read().ok()?;
        let (generation, entity) = t.slots.get(handle.slot as usize)?;
        (*generation == handle.generation)
            .then_some(*entity)
            .flatten()
    }
}

impl HandleCheck for SharedHandles {
    fn is_valid(&self, handle: Handle) -> bool {
        self.resolve(handle).is_some()
    }
}
