//! What one chunk's surface rules and carvers read from the generator.

use std::sync::Arc;

use super::super::material::SurfaceEnv;
use super::super::surface::MaterialSystem;
use super::TerrainGenerator;
use crate::biome::ChunkBiomes;
use crate::carver::{Carver, ChunkPos};
use crate::data::DataError;

impl TerrainGenerator {
    /// The surface environment of one chunk: block biomes from the zoomed noise biomes.
    pub(super) fn env(
        &self,
        cx: i32,
        cz: i32,
    ) -> Result<(Arc<SurfaceEnv>, Arc<ChunkBiomes>), DataError> {
        let biomes = Arc::new(self.chunk_biomes(cx, cz));
        let lookup = Arc::clone(&biomes);
        let surface = self.chunk_surface_level.clone();
        let env = Arc::new(SurfaceEnv::new(
            Arc::clone(&self.state),
            MaterialSystem::new(&self.state, self.sea_level)?,
            Box::new(move |x, y, z| lookup.biome(x, y, z)),
            Box::new(move |x, z| surface.sample_value(x, 0, z)),
        ));
        Ok((env, biomes))
    }

    /// The carvers of the biome at a source chunk (its lowest corner, at Y 0).
    pub(super) fn carvers_of(&self, source: ChunkPos) -> Vec<&Carver> {
        let biome = self.biome_at_quart((source.x * 16) >> 2, 0, (source.z * 16) >> 2);
        self.biome_carvers
            .get(&*biome)
            .into_iter()
            .flatten()
            .filter_map(|id| self.carvers.get(id))
            .collect()
    }
}
