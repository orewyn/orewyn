//! The inhabited times of chunks that plugins read, published by the kernel.

use orewyn_shared::world::ChunkPos;

use super::Worlds;
use crate::kernel::chunks::Times;

impl Worlds {
    /// Gives plugins the inhabited times that the kernel has counted in a world.
    pub(crate) fn publish_inhabited(&self, world: &str, times: Times) {
        if let Ok(mut all) = self.inhabited.write() {
            all.insert(world.to_owned(), times);
        }
    }

    /// The inhabited time of a loaded chunk, `None` for any other.
    pub(crate) fn inhabited_at(&self, world: &str, at: ChunkPos) -> Option<u64> {
        let chunks = self.chunks.read().ok()?;
        let chunk = chunks.get(world)?.get(&at)?;
        let all = self.inhabited.read().ok()?;
        let counted = all.get(world).and_then(|times| times.get(&at));
        Some(counted.copied().unwrap_or_else(|| chunk.inhabited_time()))
    }
}
