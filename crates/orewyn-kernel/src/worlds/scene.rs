//! What a renderer draws: the loaded chunks around a point, as the phase began.

use std::sync::Arc;

use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::{BlockRegistry, Chunk, ChunkPos};

use super::Worlds;

/// A part of a world, cheap to take: the chunks are shared, not copied.
pub struct Scene {
    /// The names of the block states.
    pub registry: Arc<BlockRegistry>,
    /// The loaded chunks of the area.
    pub chunks: Vec<Arc<Chunk>>,
}

impl Worlds {
    /// The loaded chunks from `low` to `high`, both included. Loads nothing.
    ///
    /// # Errors
    ///
    /// A handle that is no world, or an instance without a block registry.
    pub fn scene(&self, world: Handle, low: ChunkPos, high: ChunkPos) -> Result<Scene, String> {
        let id = self.known(world)?;
        let registry = self.registry.read().map_err(|_| super::lock_err())?;
        let registry = (**registry)
            .clone()
            .ok_or("this instance has no block registry")?;
        let all = self.chunks.read().map_err(|_| super::lock_err())?;
        let chunks = all.get(&id).map_or_else(Vec::new, |chunks| {
            chunks
                .values()
                .filter(|c| (low.x..=high.x).contains(&c.pos.x))
                .filter(|c| (low.z..=high.z).contains(&c.pos.z))
                .cloned()
                .collect()
        });
        Ok(Scene { registry, chunks })
    }
}
