//! Reading and writing the block entities of the loaded chunks.

use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::{BlockPos, Chunk, ChunkPos};

use super::world::WorldChunks;

impl WorldChunks {
    /// The NBT of the block entity at a position of a full chunk.
    pub(crate) fn block_entity(&self, [x, y, z]: Pos) -> Option<&[u8]> {
        let chunk = self
            .entries
            .get(&ChunkPos::of_block(x, z))?
            .chunk
            .as_ref()?;
        let entity = chunk.block_entities.get(&BlockPos { x, y, z })?;
        Some(&entity.nbt)
    }

    /// Where the block entities of the full chunks are.
    pub(crate) fn block_entity_positions(&self) -> impl Iterator<Item = Pos> {
        let chunks = self.entries.values().filter_map(|e| e.chunk.as_ref());
        chunks.flat_map(|c| c.block_entities.keys().map(|p| [p.x, p.y, p.z]))
    }

    /// Removes the block entity at a position, so the chunk is saved again.
    pub(crate) fn remove_block_entity(&mut self, [x, y, z]: Pos) {
        let Some(entry) = self.entries.get_mut(&ChunkPos::of_block(x, z)) else {
            return;
        };
        let Some(chunk) = entry.chunk.as_mut() else {
            return;
        };
        let pos = BlockPos { x, y, z };
        if chunk.block_entities.contains_key(&pos) {
            Arc::make_mut(chunk).block_entities.remove(&pos);
            entry.version += 1;
            entry.written = true;
        }
    }

    /// Sets the NBT of a block entity, so the chunk is saved again.
    pub(crate) fn set_block_entity(&mut self, [x, y, z]: Pos, nbt: Vec<u8>) {
        let Some(entry) = self.entries.get_mut(&ChunkPos::of_block(x, z)) else {
            return;
        };
        let Some(chunk) = entry.chunk.as_mut() else {
            return;
        };
        let pos = BlockPos { x, y, z };
        let chunk: &mut Chunk = Arc::make_mut(chunk);
        chunk
            .block_entities
            .insert(pos, orewyn_shared::world::BlockEntity { pos, nbt });
        entry.version += 1;
        entry.written = true;
    }
}
