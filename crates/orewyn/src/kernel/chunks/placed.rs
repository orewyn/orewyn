//! The placed entities of the loaded chunks
//! ([ADR-0262](../../../../docs/adr/ADR-0262-placed-entities-live-in-their-chunk.md)). They are
//! chunk data, like block entities: saved, unloaded and copied with their chunk.

use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::{Chunk, ChunkPos, SavedPlaced, Status};

use super::world::WorldChunks;

impl WorldChunks {
    /// Takes note of a chunk that reached `full` with placed entities.
    pub(crate) fn open_placed(&mut self, pos: ChunkPos) {
        if self.full(pos).is_some_and(|c| c.placed.is_some()) {
            self.placed.insert(pos);
        }
    }

    /// Where the chunks at `full` are.
    pub(crate) fn full_positions(&self) -> impl Iterator<Item = ChunkPos> {
        let full = |(&pos, e): (&ChunkPos, &super::entry::Entry)| {
            (e.chunk.as_ref()?.status == Status::Full).then_some(pos)
        };
        self.entries.iter().filter_map(full)
    }

    /// The loaded chunks that have placed entities, in position order.
    pub(crate) fn placed_chunks(&self) -> impl Iterator<Item = Arc<Chunk>> {
        self.placed.iter().filter_map(|&p| self.full(p))
    }

    /// The placed entities of the chunk of a block and of those around it.
    pub(crate) fn placed_near(&self, [x, _, z]: Pos) -> Vec<SavedPlaced> {
        let at = ChunkPos::of_block(x, z);
        let around = (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (at.x.saturating_add(dx), dz)));
        around
            .filter_map(|(x, dz)| {
                let z = at.z.saturating_add(dz);
                self.full(ChunkPos { x, z })
            })
            .flat_map(|c| c.placed.clone().unwrap_or_default())
            .collect()
    }

    /// Replaces the placed entity that has the UUID of `entity`, in the chunk that it is in.
    pub(crate) fn update_placed(&mut self, entity: SavedPlaced) {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        let [x, z] = [entity.position[0], entity.position[2]].map(|v| v.floor() as i32);
        let pos = ChunkPos::of_block(x, z);
        let chunk = self.entries.get_mut(&pos).and_then(|e| e.chunk.as_mut());
        let Some(placed) = chunk.and_then(|c| Arc::make_mut(c).placed.as_mut()) else {
            return;
        };
        if let Some(old) = placed.iter_mut().find(|p| p.uuid == entity.uuid) {
            *old = entity;
            self.touch(pos);
        }
    }

    /// Adds a placed entity to the chunk that it is in. `false` if that is not loaded.
    pub(crate) fn add_placed(&mut self, entity: SavedPlaced) -> bool {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        let [x, z] = [entity.position[0], entity.position[2]].map(|v| v.floor() as i32);
        let pos = ChunkPos::of_block(x, z);
        let chunk = self.entries.get_mut(&pos).and_then(|e| e.chunk.as_mut());
        let Some(chunk) = chunk.filter(|c| c.status == Status::Full) else {
            return false;
        };
        let placed = &mut Arc::make_mut(chunk).placed;
        placed.get_or_insert_default().push(entity);
        self.placed.insert(pos);
        self.touch(pos);
        true
    }

    /// Takes away the placed entity `uuid` of the chunk at `pos`.
    pub(crate) fn remove_placed(&mut self, pos: ChunkPos, uuid: [u8; 16]) {
        let chunk = self.entries.get_mut(&pos).and_then(|e| e.chunk.as_mut());
        let Some(placed) = chunk.and_then(|c| Arc::make_mut(c).placed.as_mut()) else {
            return;
        };
        placed.retain(|p| p.uuid != uuid);
        self.touch(pos);
    }
}
