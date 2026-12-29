//! What one world file holds, and the format that reads and writes it.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_shared::world::{Chunk, ChunkPos, DimensionType};

use crate::model::world_storage::WorldMeta;

/// The content of one world file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorldImage {
    /// The chunks, by position.
    pub chunks: BTreeMap<ChunkPos, Arc<Chunk>>,
    /// Data of the whole world that Orewyn does not understand, written back unchanged.
    pub user: Vec<u8>,
    /// The seed and spawn point, for a format that keeps them.
    pub meta: WorldMeta,
}

/// One whole-world format.
pub trait WorldFile: Send + Sync {
    /// Reads a file. `dimension` is the dimension type of the world.
    ///
    /// # Errors
    ///
    /// Returns a message if the file is invalid, newer than this reader, or does not fit the
    /// dimension.
    fn decode(&self, bytes: &[u8], dimension: &DimensionType) -> Result<WorldImage, String>;

    /// Writes a file.
    ///
    /// # Errors
    ///
    /// Returns a message if the format cannot hold the world.
    fn encode(&self, image: &WorldImage, dimension: &DimensionType) -> Result<Vec<u8>, String>;

    /// What `encode` drops of `chunk`, as [`WorldStorage::losses`].
    fn losses(&self, _chunk: &Chunk) -> Vec<&'static str> {
        Vec::new()
    }

    /// Whether the format keeps the seed and spawn point of [`WorldImage::meta`].
    fn keeps_meta(&self) -> bool {
        false
    }
}
