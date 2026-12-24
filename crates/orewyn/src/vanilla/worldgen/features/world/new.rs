//! Making the world of one seed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use orewyn_shared::world::Preset;

use super::FeatureWorld;
use super::library_of;
use crate::vanilla::worldgen::blending::OldTerrain;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::decorate::Decorator;
use crate::vanilla::worldgen::features::region::LEVEL_RANDOM;
use crate::vanilla::worldgen::features::region::Region;
use crate::vanilla::worldgen::stem::Stem;
use crate::vanilla::worldgen::terrain::TerrainGenerator;

impl FeatureWorld {
    /// An overworld of one seed over the extracted data in `vanilla_dir`.
    ///
    /// # Errors
    /// When the data is missing or malformed.
    pub fn new(vanilla_dir: &Path, seed: i64) -> Result<Self, DataError> {
        Self::for_stem(vanilla_dir, Stem::OVERWORLD, seed)
    }

    /// A world of the dimension of `stem`.
    ///
    /// # Errors
    /// When the data is missing or malformed.
    pub fn for_stem(vanilla_dir: &Path, stem: Stem, seed: i64) -> Result<Self, DataError> {
        Self::for_preset(vanilla_dir, stem, seed, &Preset::Normal)
    }

    /// [`Self::for_stem`] under a world preset.
    ///
    /// # Errors
    /// When the data is missing or malformed.
    pub fn for_preset(
        vanilla_dir: &Path,
        stem: Stem,
        seed: i64,
        preset: &Preset,
    ) -> Result<Self, DataError> {
        Self::for_world(vanilla_dir, stem, seed, preset, None)
    }

    /// [`Self::for_preset`], blending with the old chunks of a world if it has `old` ones.
    ///
    /// # Errors
    /// When the data is missing or malformed.
    pub fn for_world(
        vanilla_dir: &Path,
        stem: Stem,
        seed: i64,
        preset: &Preset,
        old: Option<Arc<OldTerrain>>,
    ) -> Result<Self, DataError> {
        let lib = library_of(vanilla_dir)?;
        let shared = Arc::clone(&lib.shared);
        let terrain = TerrainGenerator::for_world(vanilla_dir, stem, seed, preset, old)?;
        let mut region = Region::new(shared, seed, stem.dimension, terrain.anchors());
        region.set_level_random(terrain.random_factory(LEVEL_RANDOM));
        Ok(Self {
            decorator: Decorator::for_world(terrain.possible_biomes(), lib, seed, terrain.flat())?,
            region,
            terrain,
            biomes: BTreeMap::new(),
            decorated: BTreeSet::new(),
            structures: None,
        })
    }
}
