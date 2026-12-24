//! What one chunk's noise step, surface rules and carvers read from the generator.

use std::sync::Arc;

use super::super::aquifer::{Aquifer, NoiseBasedAquifer, SeaFluidPicker};
use super::super::material::SurfaceEnv;
use super::super::surface::MaterialSystem;
use super::TerrainGenerator;
use crate::vanilla::worldgen::biome::ChunkBiomes;
use crate::vanilla::worldgen::carver::{Carver, ChunkPos};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::volume::Volume;

impl TerrainGenerator {
    /// The aquifer of the settings, or the disabled one, over the dimension's sea.
    pub(in crate::vanilla::worldgen::terrain) fn aquifer(&self, volume: &Volume) -> Aquifer {
        let picker = Box::new(SeaFluidPicker::new(
            self.settings.sea_level,
            self.settings.default_fluid,
        ));
        let Some(config) = &self.aquifer_config else {
            return Aquifer::Disabled(picker);
        };
        Aquifer::Noise(Box::new(NoiseBasedAquifer::new(
            config.clone(),
            self.state.random_factory("minecraft:aquifer"),
            volume,
            picker,
        )))
    }

    /// The surface environment of one chunk: block biomes from the zoomed noise biomes.
    pub(super) fn env(
        &self,
        cx: i32,
        cz: i32,
    ) -> Result<(Arc<SurfaceEnv>, Arc<ChunkBiomes>), DataError> {
        let biomes = Arc::new(self.chunk_biomes(cx, cz));
        let lookup = Arc::clone(&biomes);
        let surface = self.chunk_surface_level.clone();
        let env = SurfaceEnv::new(
            Arc::clone(&self.state),
            MaterialSystem::new(&self.state, self.settings.sea_level)?,
            Box::new(move |x, y, z| lookup.biome(x, y, z)),
            Box::new(move |x, z| surface.sample_value(x, 0, z)),
        )
        .with_chunk_biomes(biomes.distinct());
        Ok((Arc::new(env), biomes))
    }

    /// The carvers of the biome at a source chunk (its lowest corner, at Y 0).
    pub(super) fn carvers_of(&self, source: ChunkPos) -> impl Iterator<Item = &Carver> {
        let biome = self.source_biome(source);
        self.biome_carvers
            .get(&*biome)
            .into_iter()
            .flatten()
            .filter_map(|id| self.carvers.get(id))
    }
}
