//! `getBaseColumn`: the noise and aquifer result of one column, which structures read for
//! heights before any chunk is built.

use super::{NoiseChunk, NoiseColumn, TerrainGenerator};
use std::sync::Arc;

use crate::biome::SearchMemory;
use crate::data::DataError;
use crate::volume::Volume;

impl TerrainGenerator {
    /// The world seed.
    #[must_use]
    pub fn seed(&self) -> i64 {
        self.seed
    }

    /// The biome at a quart position, keeping the search memory between calls as one vanilla
    /// thread does, which decides ties.
    pub(crate) fn biome_with_memory(
        &self,
        qx: i32,
        qy: i32,
        qz: i32,
        memory: &mut SearchMemory,
    ) -> Arc<str> {
        self.biomes.biome_remembering(qx, qy, qz, memory)
    }

    /// The column of blocks at `(x, z)` as the noise step alone makes it, without carvers,
    /// surface rules or structures.
    ///
    /// # Errors
    /// When the aquifer settings are malformed.
    pub fn base_column(&self, x: i32, z: i32) -> Result<NoiseColumn, DataError> {
        let anchors = self.anchors();
        let volume = Volume::new([1, anchors.height as usize, 1], [x, anchors.min_y, z]);
        let aquifer = self.aquifer(&volume);
        let mut noise = NoiseChunk::new(volume, &self.final_density, aquifer);
        Ok(noise.prepare_column(0, 0))
    }
}
