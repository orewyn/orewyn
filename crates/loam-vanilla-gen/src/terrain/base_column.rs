//! `getBaseColumn`: the noise and aquifer result of one column, which structures read for
//! heights before any chunk is built.

use super::aquifer::{Aquifer, NoiseBasedAquifer, SeaFluidPicker};
use super::{Block, NoiseChunk, NoiseColumn, TerrainGenerator};
use crate::state::Anchors;
use crate::volume::Volume;

impl TerrainGenerator {
    /// The world seed.
    #[must_use]
    pub fn seed(&self) -> i64 {
        self.seed
    }

    /// The column of blocks at `(x, z)` as the noise step alone makes it, without carvers,
    /// surface rules or structures.
    #[must_use]
    pub fn base_column(&self, x: i32, z: i32) -> NoiseColumn {
        let anchors = Anchors::OVERWORLD;
        let volume = Volume::new([1, anchors.height as usize, 1], [x, anchors.min_y, z]);
        let picker = SeaFluidPicker::new(anchors.sea_level, Block::new("minecraft:water"));
        let aquifer = Aquifer::Noise(Box::new(NoiseBasedAquifer::new(
            self.aquifer_config.clone(),
            self.state.random_factory("minecraft:aquifer"),
            &volume,
            Box::new(picker),
        )));
        let mut noise = NoiseChunk::new(volume, &self.final_density, aquifer);
        noise.prepare_column(0, 0)
    }
}
