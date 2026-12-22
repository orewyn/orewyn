//! `getBaseColumn`: the noise and aquifer result of one column, which structures read for
//! heights before any chunk is built.

use super::aquifer::{Aquifer, Config, NoiseBasedAquifer, SeaFluidPicker};
use super::{Block, NoiseChunk, NoiseColumn, TerrainGenerator};
use crate::biome::{SearchMemory, TargetPoint};
use crate::data::DataError;
use crate::state::Anchors;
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
    ) -> &str {
        let (x, y, z) = (qx << 2, qy << 2, qz << 2);
        let values = [0, 1, 2, 3, 4, 5].map(|i| self.climate.0[i].sample_value(x, y, z));
        self.biome_source
            .find(TargetPoint::from_floats(values), memory)
    }

    /// The column of blocks at `(x, z)` as the noise step alone makes it, without carvers,
    /// surface rules or structures.
    ///
    /// # Errors
    /// When the aquifer settings are malformed.
    pub fn base_column(&self, x: i32, z: i32) -> Result<NoiseColumn, DataError> {
        let anchors = Anchors::OVERWORLD;
        let volume = Volume::new([1, anchors.height as usize, 1], [x, anchors.min_y, z]);
        let picker = SeaFluidPicker::new(anchors.sea_level, Block::new("minecraft:water"));
        let aquifer = Aquifer::Noise(Box::new(NoiseBasedAquifer::new(
            Config::from_json(&self.state, &self.settings["aquifers"])?,
            self.state.random_factory("minecraft:aquifer"),
            &volume,
            Box::new(picker),
        )));
        let mut noise = NoiseChunk::new(volume, &self.final_density, aquifer);
        Ok(noise.prepare_column(0, 0))
    }
}
