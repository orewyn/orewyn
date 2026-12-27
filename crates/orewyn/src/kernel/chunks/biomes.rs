//! Writes the biome of a block.

use std::sync::Arc;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;

use super::world::WorldChunks;

impl WorldChunks {
    /// Sets the biome of a block of a full chunk, to be saved. Says whether it changed.
    pub(crate) fn set_biome(&mut self, [x, y, z]: Pos, biome: u32) -> bool {
        let at = ChunkPos::of_block(x, z);
        let old = self.full(at).and_then(|c| c.biome(x, y, z));
        if old.is_none_or(|old| old == biome) {
            return false;
        }
        let Some(entry) = self.entries.get_mut(&at) else {
            return false;
        };
        let Some(chunk) = entry.chunk.as_mut() else {
            return false;
        };
        Arc::make_mut(chunk).set_biome(x, y, z, biome);
        entry.version += 1;
        entry.written = true;
        true
    }
}
