//! The stored chunks of an older version, which a generator blends new terrain with.

use crate::world::chunk::Chunk;
use crate::world::pos::ChunkPos;
use crate::world::prelude::*;

/// A stored chunk that an older version generated. New terrain next to it is blended
/// with it, as vanilla does.
#[derive(Debug, Clone)]
pub struct OldChunk {
    /// The chunk, upgraded.
    pub chunk: Chunk,
    /// The lowest chunk section of its old terrain.
    pub min_section: i32,
    /// The chunk section above the highest one of its old terrain.
    pub max_section: i32,
    /// The surface heights that vanilla saved for it, if it saved any.
    pub heights: Option<Vec<f32>>,
}

/// The old chunks of the storage of a world. The defaults are those of a storage that holds
/// none.
pub trait OldChunks: Send + Sync {
    /// Whether `world`, which is open, can hold chunks that [`old_chunk`](Self::old_chunk) returns.
    /// A generator does not blend where this returns `false`.
    fn may_hold_old_chunks(&self, _world: &str) -> bool {
        false
    }

    /// The stored chunk at `pos` if an older version generated it. The default is that
    /// the storage holds no old chunks.
    ///
    /// # Errors
    ///
    /// Returns a message if the chunk cannot be read.
    fn old_chunk(&self, _world: &str, _pos: ChunkPos) -> Result<Option<OldChunk>, String> {
        Ok(None)
    }

    /// Tells storage the surface heights that blending computed for the old chunk at `pos`, to save
    /// them with it. Then players who dig it later do not change how new terrain meets it.
    /// `f32::MAX` is a height that is not computed. The default does nothing.
    fn keep_blending_heights(&self, _world: &str, _pos: ChunkPos, _heights: &[f32]) {}
}
