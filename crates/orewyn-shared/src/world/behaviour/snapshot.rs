//! A view of the chunks that were copied, for a provider that runs where the world is not.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;

use super::{BlockView, Pos};
use crate::world::chunk::Chunk;
use crate::world::pos::ChunkPos;
use crate::world::prelude::*;

/// Chunks by their position. Outside them there is no world, as outside the loaded one.
pub struct Snapshot {
    /// The chunks.
    pub chunks: BTreeMap<ChunkPos, Arc<Chunk>>,
    /// The dimension type of the world.
    pub dimension_type: String,
}

impl Snapshot {
    /// A snapshot of `chunks` of a world of `dimension_type`.
    #[must_use]
    pub fn new(chunks: impl IntoIterator<Item = Arc<Chunk>>, dimension_type: &str) -> Self {
        Self {
            chunks: chunks.into_iter().map(|c| (c.pos, c)).collect(),
            dimension_type: dimension_type.into(),
        }
    }
}

impl BlockView for Snapshot {
    fn state(&self, [x, y, z]: Pos) -> Option<u32> {
        self.chunks.get(&ChunkPos::of_block(x, z))?.block(x, y, z)
    }

    fn biome(&self, [x, y, z]: Pos) -> Option<u32> {
        self.chunks.get(&ChunkPos::of_block(x, z))?.biome(x, y, z)
    }

    fn dimension_type(&self) -> &str {
        &self.dimension_type
    }
}
