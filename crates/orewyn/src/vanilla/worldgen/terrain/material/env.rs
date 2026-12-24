//! What the surface conditions need from the world: the random state, the surface system,
//! and where biomes and the preliminary surface come from.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use crate::vanilla::worldgen::biome::BiomeTemperature;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::state::RandomState;
use crate::vanilla::worldgen::terrain::surface::MaterialSystem;

/// Where the biome at a block comes from: its id, such as `minecraft:plains`.
pub type BiomeLookup = Box<dyn Fn(i32, i32, i32) -> Arc<str> + Send + Sync>;

/// The preliminary surface level of a column, sampled at a point.
pub type SurfaceLookup = Box<dyn Fn(i32, i32) -> f32 + Send + Sync>;

/// The world state that material conditions read.
pub struct SurfaceEnv {
    /// The seed's noises and random factories.
    pub state: Arc<RandomState>,
    /// The surface depth noise and the clay bands.
    pub system: MaterialSystem,
    biome_at: BiomeLookup,
    preliminary_surface_at: SurfaceLookup,
    chunk_biomes: Option<Vec<Arc<str>>>,
    temperatures: Mutex<BTreeMap<String, BiomeTemperature>>,
}

impl std::fmt::Debug for SurfaceEnv {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SurfaceEnv").finish_non_exhaustive()
    }
}

impl SurfaceEnv {
    /// An environment over `state`, with the biome and the preliminary surface lookups.
    #[must_use]
    pub fn new(
        state: Arc<RandomState>,
        system: MaterialSystem,
        biome_at: BiomeLookup,
        preliminary_surface_at: SurfaceLookup,
    ) -> Self {
        Self {
            state,
            system,
            biome_at,
            preliminary_surface_at,
            chunk_biomes: None,
            temperatures: Mutex::new(BTreeMap::new()),
        }
    }

    /// For the environment of one chunk: every biome that the lookup can answer for its
    /// blocks, so that rules of other biomes are left out.
    #[must_use]
    pub fn with_chunk_biomes(mut self, biomes: Vec<Arc<str>>) -> Self {
        self.chunk_biomes = Some(biomes);
        self
    }

    /// The biomes of [`Self::with_chunk_biomes`].
    #[must_use]
    pub fn chunk_biomes(&self) -> Option<&[Arc<str>]> {
        self.chunk_biomes.as_deref()
    }

    /// The biome id at a block.
    #[must_use]
    pub fn biome(&self, x: i32, y: i32, z: i32) -> Arc<str> {
        (self.biome_at)(x, y, z)
    }

    /// The preliminary surface level of a column.
    #[must_use]
    pub fn preliminary_surface(&self, x: i32, z: i32) -> f32 {
        (self.preliminary_surface_at)(x, z)
    }

    /// The temperature settings of a biome, read once.
    ///
    /// # Errors
    /// When the biome file is missing or malformed.
    pub fn temperature(&self, biome: &str) -> Result<BiomeTemperature, DataError> {
        let mut cache = self
            .temperatures
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(found) = cache.get(biome) {
            return Ok(*found);
        }
        let loaded = BiomeTemperature::load(self.state.data(), biome)?;
        cache.insert(biome.to_owned(), loaded);
        Ok(loaded)
    }
}
