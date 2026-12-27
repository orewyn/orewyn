//! Where the structures of a world are, as far as the spawn cycle cares. It has the boxes of the
//! pieces of each start, and which starts reach which chunk.

use alloc::sync::Arc;

use crate::world::ChunkPos;
use crate::world::prelude::{String, Vec};

/// One structure start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructureBounds {
    /// The structure, such as `minecraft:fortress`.
    pub id: String,
    /// The box of each piece: the lowest corner, then the highest.
    pub pieces: Vec<[i32; 6]>,
}

/// What one chunk holds of the structures.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChunkBounds {
    /// The starts in this chunk.
    pub starts: Vec<Arc<StructureBounds>>,
    /// By structure, the chunks whose start of it reaches this chunk.
    pub references: Vec<(String, Vec<ChunkPos>)>,
}
