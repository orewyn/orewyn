//! `getBaseColumn`: the noise and aquifer result of one column, which structures read for
//! heights before any chunk is built.

use super::{NoiseChunk, NoiseColumn, TerrainGenerator};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::volume::Volume;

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
        if let Some(layers) = &self.layers {
            return layers.column(self.stem.dimension);
        }
        let anchors = self.anchors();
        let volume = Volume::new([1, java::index(anchors.height), 1], [x, anchors.min_y, z]);
        let aquifer = self.aquifer(&volume);
        let mut noise = NoiseChunk::new(volume, &self.final_density, aquifer);
        let mut column = NoiseColumn::new(volume.min_y, volume.size_y);
        noise.prepare_column(0, 0, &mut column);
        column
    }
}
