//! Saving the entities of a world with their chunks, and taking them up again when a chunk
//! loads ([ADR-0448](../../../../docs/adr/ADR-0448-entities-are-saved-with-their-chunk.md)).
//! A chunk holds its entities only as they were loaded or as they are about to be saved: the
//! kernel writes them into it just before a save, and removes them when it has left memory.
//!
//! An entity in a chunk that is not loaded stays in the store, and its chunk loads for it
//! ([ADR-0465](../../../../docs/adr/ADR-0465-entities-load-the-chunk-they-are-in.md)).
//!
//! `ponytail:` fishing bobbers and lightning are not saved. Upgrade path: save the line of a
//! bobber with its angler.

use std::collections::{BTreeMap, BTreeSet};

mod carried;
mod crews;
mod exposure;
pub(super) mod record;
mod reload;
mod restore;
mod revive;

pub(crate) use record::{is_mob, is_mob_kind};

use orewyn_shared::world::{ChunkPos, SavedEntity};

use crate::kernel::chunks::{WorldChunks, chunk_of};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Puts the entities of the chunks that loaded into the world.
    pub(crate) fn take_up_entities(&mut self, world: &str) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let arrived = chunks.take_arrived();
        let any = !arrived.is_empty();
        for (pos, stored) in arrived {
            let dormant = self
                .settle_structure(world, pos, stored)
                .into_iter()
                .filter_map(|saved| self.revive_entity(world, Some(pos), saved).err().flatten())
                .map(|kept| *kept)
                .collect();
            if let Some(chunks) = self.chunks.get_mut(world) {
                chunks.keep_entities(pos, dormant);
            }
        }
        if any {
            self.move_points_into_copy(world);
        }
        self.board_vehicles(world);
    }

    /// The entities of a world that are saved and ride no entity, by their chunk. One in a
    /// boat or a minecart is with the chunk of that.
    fn entities_by_chunk(&self, world: &str) -> BTreeMap<ChunkPos, Vec<EntityId>> {
        let mut by_chunk: BTreeMap<ChunkPos, Vec<EntityId>> = BTreeMap::new();
        let roots = self.entities.all.of(world);
        for (&id, e) in roots.filter(|(_, e)| {
            e.vehicle
                .is_none_or(|v| !self.entities.all.contains_key(&v))
        }) {
            if self.is_saved(id) {
                let hull = e.vehicle.and_then(|v| self.entities.riding.hull(v));
                let [x, _, z] = hull.map_or(e.position, |h| h.position);
                let at = chunk_of(x, z);
                by_chunk.entry(at).or_default().push(id);
            }
        }
        by_chunk
    }

    /// Writes the entities of a world into its chunks, ahead of a save.
    pub(crate) fn stow_entities(&mut self, world: &str) {
        self.take_up_entities(world);
        let by_chunk = self.entities_by_chunk(world);
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let all = chunks.populated().chain(by_chunk.keys().copied()).collect();
        let carried = self.save_carried(world);
        self.write_into(world, all, &by_chunk, &carried);
        self.stow_crews(world, None, &carried);
    }

    /// [`Self::stow_entities`] for the chunks that are about to leave, in a tick that saves no
    /// other: writing the entities of every chunk in each such tick cost more than all that
    /// left (orewyn/orewyn#3310).
    pub(crate) fn stow_leaving(&mut self, world: &str, gone: &[ChunkPos]) {
        self.take_up_entities(world);
        let by_chunk = self.entities_by_chunk(world);
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let populated = |pos: &ChunkPos| chunks.is_populated(*pos) || by_chunk.contains_key(pos);
        let leaving = gone.iter().copied().filter(populated).collect();
        let carried = self.save_carried(world);
        self.write_into(world, leaving, &by_chunk, &carried);
        self.stow_crews(world, Some(gone), &carried);
    }

    fn write_into(
        &mut self,
        world: &str,
        all: BTreeSet<ChunkPos>,
        by_chunk: &BTreeMap<ChunkPos, Vec<EntityId>>,
        carried: &BTreeSet<EntityId>,
    ) {
        for pos in all {
            let live: Vec<SavedEntity> = by_chunk
                .get(&pos)
                .into_iter()
                .flatten()
                .filter(|&&id| !self.sits_in_chunk_vehicle(id) && !carried.contains(&id))
                .filter_map(|&id| self.record(id))
                .collect();
            if let Some(chunks) = self.chunks.get_mut(world) {
                chunks.stow_entities(pos, live);
            }
        }
    }

    /// Loads the chunks that are not loaded and hold entities, in the ticks that look for them.
    pub(crate) fn hold_stray_entities(&mut self, world: &str) {
        if !self
            .chunks
            .get(world)
            .is_some_and(WorldChunks::looks_for_strays)
        {
            return;
        }
        let by_chunk = self.entities_by_chunk(world);
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.hold_strays(by_chunk.into_keys());
        }
    }

    /// [`Self::stow_entities`] for a save that a later tick cannot complete: the chunks of
    /// the entities load first.
    pub(crate) fn settle_entities(&mut self, world: &str) {
        let by_chunk = self.entities_by_chunk(world);
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.load_strays(&self.pool, by_chunk.into_keys());
        }
        // A chunk that was generated for them is saved before the next tick, which would
        // have brought its animals.
        self.take_up_entities(world);
        self.populate_new_chunks();
        self.stow_entities(world);
    }

    /// Removes the entities of the chunks that left memory, which storage has now.
    pub(crate) fn drop_stored_entities(&mut self, world: &str, unloaded: &[ChunkPos]) {
        if unloaded.is_empty() {
            return;
        }
        let gone: Vec<EntityId> = self
            .entities_by_chunk(world)
            .into_iter()
            .filter(|(pos, _)| unloaded.binary_search(pos).is_ok())
            .flat_map(|(_, ids)| ids)
            .collect();
        for id in gone {
            self.unload_with_riders(id);
        }
    }

    pub(crate) fn unload_with_riders(&mut self, id: EntityId) {
        let riders = self.entities.all.get(&id).map(|e| e.riders.clone());
        for rider in riders.unwrap_or_default() {
            self.unload_with_riders(rider);
        }
        self.forget_leash(id);
        self.unload_entity(id);
    }

    /// Removes the entities of a world that no plugin spawned, as a reset of a copy does.
    pub(crate) fn drop_unowned_entities(&mut self, world: &str) {
        let gone: Vec<EntityId> = self
            .entities
            .all
            .of(world)
            .filter(|(_, e)| e.owner.is_none())
            .map(|(&id, _)| id)
            .collect();
        for id in gone {
            self.forget_leash(id);
            self.forget_scores(id);
            self.unload_entity(id);
        }
    }
}
