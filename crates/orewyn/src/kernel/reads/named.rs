//! What plugins read of the values of entities that they name by UUID: those of the entity
//! table and those placed in loaded chunks, while a plugin imports the calls.

use std::collections::BTreeMap;
use std::sync::{Arc, Weak};

use orewyn_shared::world::{Chunk, ChunkPos};
use uuid::Uuid;

use super::Reads;
use crate::kernel::entities::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::table::Writer;
use crate::kernel::worlds::{NamedValues, Worlds};

/// A chunk whose placed entities are published. A chunk that changes is a new one, which
/// the weak pointer tells apart without keeping the old one.
type Placed = (Weak<Chunk>, Vec<Uuid>);

#[derive(Debug, Default)]
pub(super) struct Named {
    /// Whether the table has been published once.
    primed: bool,
    /// The name under which each entity of the table is published.
    entities: BTreeMap<EntityId, (String, Uuid)>,
    chunks: BTreeMap<(String, ChunkPos), Placed>,
}

impl Reads {
    /// Adds an entity that appeared in this tick, so that the plugins that hear of it can
    /// name it before the tick publishes.
    pub(crate) fn name_spawned(&mut self, worlds: &Worlds, id: EntityId, e: &Entity) {
        if !worlds.wants_named_entities() {
            return;
        }
        let name = (e.world().clone(), e.uuid);
        self.named.entities.insert(id, name.clone());
        worlds.update_named_entities(|held| {
            held.insert(name, Arc::from(e.values.as_slice()));
        });
    }
}

impl State {
    pub(super) fn publish_named_entities(&mut self, changed: &[EntityId]) {
        if !self.worlds.wants_named_entities() {
            return;
        }
        let worlds = Arc::clone(&self.worlds);
        let mut named = std::mem::take(&mut self.reads.named);
        let all = (!named.primed).then(|| self.all_entities());
        let changed = all.as_deref().unwrap_or(changed);
        named.primed = true;
        worlds.update_named_entities(|held| {
            self.name_entities(&mut named, held, changed);
            self.name_placed(&mut named, held);
            debug_assert!(**held == self.all_named(), "a change was not published");
        });
        self.reads.named = named;
    }

    fn name_entities(
        &self,
        named: &mut Named,
        held: &mut Writer<'_, NamedValues>,
        changed: &[EntityId],
    ) {
        for id in changed {
            let e = self.entities.all.get(id);
            if let Some(old) = named.entities.get(id)
                && !e.is_some_and(|e| old.0 == *e.world() && old.1 == e.uuid)
            {
                held.remove(old);
                named.entities.remove(id);
            }
        }
        for &id in changed {
            let Some(e) = self.entities.all.get(&id) else {
                continue;
            };
            let name = named
                .entities
                .entry(id)
                .or_insert_with(|| (e.world().clone(), e.uuid));
            if held.get(name).is_none_or(|v| **v != *e.values) {
                held.insert(name.clone(), Arc::from(e.values.as_slice()));
            }
        }
    }

    /// Publishes the placed entities of the chunks that are new or changed, and takes away
    /// those of the chunks that are gone.
    fn name_placed(&self, named: &mut Named, held: &mut Writer<'_, NamedValues>) {
        let mut fresh = Vec::new();
        let mut kept = BTreeMap::new();
        for (world, chunks) in &self.chunks {
            for chunk in chunks.placed_chunks() {
                let at = (world.clone(), chunk.pos);
                let weak = Arc::downgrade(&chunk);
                match named.chunks.remove(&at) {
                    Some(old) if old.0.ptr_eq(&weak) => {
                        kept.insert(at, old);
                    }
                    old => {
                        named.chunks.extend(old.map(|old| (at.clone(), old)));
                        fresh.push((at, chunk));
                    }
                }
            }
        }
        for ((world, _), (_, uuids)) in std::mem::replace(&mut named.chunks, kept) {
            for uuid in uuids {
                self.unname(held, &world, uuid);
            }
        }
        for (at, chunk) in fresh {
            let mut uuids = Vec::new();
            for placed in chunk.placed.iter().flatten() {
                let uuid = Uuid::from_bytes(placed.uuid);
                held.insert((at.0.clone(), uuid), Arc::from(placed.values.as_slice()));
                uuids.push(uuid);
            }
            named.chunks.insert(at, (Arc::downgrade(&chunk), uuids));
        }
    }

    /// Takes away a placed entity, unless it is now an entity of the table.
    fn unname(&self, held: &mut Writer<'_, NamedValues>, world: &str, uuid: Uuid) {
        let name = (world.to_owned(), uuid);
        match self.entities.find(uuid).filter(|(_, e)| e.world() == world) {
            Some((_, e)) => held.insert(name, Arc::from(e.values.as_slice())),
            None => held.remove(&name),
        };
    }

    /// Every value, gathered from nothing: what the published map must hold.
    fn all_named(&self) -> NamedValues {
        let stored = self.entities.all.values();
        let mut all: NamedValues = stored
            .map(|e| {
                (
                    (e.world().clone(), e.uuid),
                    Arc::<[u8]>::from(e.values.as_slice()),
                )
            })
            .collect();
        for (world, chunks) in &self.chunks {
            for chunk in chunks.placed_chunks() {
                for placed in chunk.placed.iter().flatten() {
                    let name = (world.clone(), Uuid::from_bytes(placed.uuid));
                    all.insert(name, Arc::from(placed.values.as_slice()));
                }
            }
        }
        all
    }
}
