//! One decorated chunk that depends on nothing generated before it, for a served world.

use super::FeatureWorld;
use crate::worldgen::data::DataError;
use crate::worldgen::features::region::ChunkData;

/// Where the undecorated chunk at a position comes from: made with
/// [`FeatureWorld::undecorated`], or kept from an earlier request.
pub type Terrain<'a> = dyn FnMut(&FeatureWorld, (i32, i32)) -> Result<ChunkData, DataError> + 'a;

impl FeatureWorld {
    /// Decorates chunk `(cx, cz)` as [`Self::generate`] does, but from undecorated chunks
    /// each time, so the answer depends only on the seed and the position, whatever was asked
    /// before and on which worker.
    ///
    /// # Errors
    /// When the data of the terrain or of a feature is missing or malformed.
    // ponytail: each request decorates 9 chunks to keep one. Upgrade path: keep what each
    // chunk's decoration wrote and replay it for the neighbours.
    pub fn generate_alone(
        &mut self,
        cx: i32,
        cz: i32,
        terrain: &mut Terrain<'_>,
    ) -> Result<(), DataError> {
        self.region.retain(|_| false);
        self.decorated.clear();
        self.biomes.clear();
        for dz in -2..=2 {
            for dx in -2..=2 {
                let pos = (cx + dx, cz + dz);
                let chunk = terrain(self, pos)?;
                self.insert_chunk(pos, chunk);
            }
        }
        self.generate(cx, cz)
    }
}
