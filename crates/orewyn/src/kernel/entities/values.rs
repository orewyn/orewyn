//! What plugins store on the entities of the store and of the loaded chunks
//! ([ADR i1034](../../../../../docs/adr/i1034-data-that-plugins-store-on-entities.md),
//! [ADR i1140](../../../../../docs/adr/i1140-entities-are-named-by-uuid-for-stored-data.md)).

use uuid::Uuid;

use orewyn_shared::world::plugin_data;

use crate::kernel::tick::State;
use crate::kernel::worlds::{EntityTarget, EntityWrite, NamedValues};

/// `now` with the write applied. The writes of a tick apply by plugin and not as they were
/// asked, so what the plugin may do is checked again.
fn written(now: &[u8], write: &EntityWrite) -> Option<Vec<u8>> {
    let value = plugin_data::checked(now, &write.plugin, &write.key, &write.entry);
    value
        .and_then(|value| plugin_data::with(now, &write.key, value))
        .ok()
}

impl State {
    /// [`Op::EntityData`](crate::kernel::worlds::Op::EntityData).
    pub(crate) fn write_entity_data(&mut self, write: &EntityWrite) {
        let id = match &write.target {
            EntityTarget::Owned(key) => self.entities.owned.get(key).copied(),
            EntityTarget::Named(world, uuid) => {
                let found = self.entities.find(*uuid);
                let id = found.filter(|(_, e)| e.world() == world).map(|(id, _)| id);
                if id.is_none() {
                    self.write_placed_data(world, *uuid, write);
                }
                id
            }
        };
        let Some(entity) = id.and_then(|id| self.entities.all.get_mut(&id)) else {
            return;
        };
        if let Some(next) = written(&entity.values, write) {
            entity.values = next;
        }
    }

    fn write_placed_data(&mut self, world: &str, uuid: Uuid, write: &EntityWrite) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let uuid = uuid.into_bytes();
        let found = chunks.placed_chunks().find_map(|c| {
            let placed = c.placed.iter().flatten();
            placed.into_iter().find(|p| p.uuid == uuid).cloned()
        });
        if let Some(mut entity) = found
            && let Some(next) = written(&entity.values, write)
        {
            entity.values = next;
            chunks.update_placed(entity);
        }
    }

    /// Publishes what plugins read of entities that they name by UUID.
    pub(crate) fn publish_named_entities(&mut self) {
        if !self.worlds.wants_named_entities() {
            return;
        }
        // ponytail: copies the name and values of every entity each tick while a plugin imports
        // the calls; keep the map as entities and chunks come and go once a profile shows it.
        let stored = self.entities.all.values();
        let mut named: NamedValues = stored
            .map(|e| ((e.world().clone(), e.uuid), e.values.clone()))
            .collect();
        for (world, chunks) in &self.chunks {
            for chunk in chunks.placed_chunks() {
                for placed in chunk.placed.iter().flatten() {
                    let name = (world.clone(), Uuid::from_bytes(placed.uuid));
                    named.insert(name, placed.values.clone());
                }
            }
        }
        self.worlds.publish_named_entities(named);
    }
}
