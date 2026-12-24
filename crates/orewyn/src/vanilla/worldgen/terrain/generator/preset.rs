//! What a world preset changes in the generator of the overworld.

use orewyn_shared::world::Preset;

use super::TerrainGenerator;
use crate::vanilla::worldgen::biome::{BiomeContext, BiomeProvider, FixedBiome};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::stem::Stem;

/// The noise settings file of `stem` under `preset`.
pub(super) fn noise_settings(stem: &Stem, preset: &Preset) -> &'static str {
    match preset {
        Preset::LargeBiomes => "large_biomes",
        Preset::Amplified => "amplified",
        _ => stem.noise_settings,
    }
}

/// The biome source of `stem` under `preset`.
pub(super) fn biomes(
    stem: &Stem,
    preset: &Preset,
    context: &BiomeContext<'_>,
) -> Result<Box<dyn BiomeProvider>, DataError> {
    Ok(match preset {
        Preset::SingleBiome(biome) => Box::new(FixedBiome::new(biome)),
        Preset::Flat(flat) => Box::new(FixedBiome::new(&flat.biome)),
        _ => (stem.biomes)(context)?,
    })
}

impl TerrainGenerator {
    /// The settings of a flat world.
    #[must_use]
    pub fn flat(&self) -> Option<&orewyn_shared::world::preset::Flat> {
        self.layers.as_ref().map(|l| &l.settings)
    }

    /// Whether the world lets the structure set `id` start.
    #[must_use]
    pub fn allows_structure_set(&self, id: &str) -> bool {
        let allowed = self.flat().and_then(|f| f.structure_sets.as_ref());
        allowed.is_none_or(|sets| sets.iter().any(|s| s == id))
    }

    /// The seed of the ring positions: a flat world has the same rings for every seed.
    #[must_use]
    pub fn ring_seed(&self) -> i64 {
        if self.layers.is_some() { 0 } else { self.seed }
    }
}
