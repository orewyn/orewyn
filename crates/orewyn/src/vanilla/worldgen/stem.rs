//! `LevelStem`: what tells one dimension's generation from another. Everything else is read from
//! the noise settings and the biomes that the stem names.

use orewyn_shared::world::{Dimension, DimensionType};

use crate::vanilla::worldgen::biome::{
    BiomeContext, BiomeProvider, BiomeSourceFactory, EndBiomeSource, MultiNoise,
};
use crate::vanilla::worldgen::data::DataError;

/// One dimension as the generator sees it.
#[derive(Clone, Copy)]
pub struct Stem {
    /// The plugin ID of the generator, such as `vanilla:nether`.
    pub id: &'static str,
    /// The dimension type that the generator fills.
    pub dimension_type: &'static str,
    /// The extent of the level: chunks and biomes cover it, the noise may cover less.
    pub dimension: Dimension,
    /// Whether a ceiling closes the dimension, so that the spawn search looks below it.
    pub ceiling: bool,
    /// The file of `worldgen/noise_settings`.
    pub noise_settings: &'static str,
    /// Where the noise biomes come from.
    pub biomes: BiomeSourceFactory,
}

impl Stem {
    /// `vanilla:overworld`.
    pub const OVERWORLD: Self = Self {
        id: "vanilla:overworld",
        dimension_type: DimensionType::OVERWORLD,
        dimension: Dimension::OVERWORLD,
        ceiling: false,
        noise_settings: "overworld",
        biomes: |context| multi_noise(context, "overworld"),
    };

    /// `vanilla:nether`.
    pub const NETHER: Self = Self {
        id: "vanilla:nether",
        dimension_type: DimensionType::THE_NETHER,
        dimension: Dimension::NETHER,
        ceiling: true,
        noise_settings: "nether",
        biomes: |context| multi_noise(context, "nether"),
    };

    /// `vanilla:end`.
    pub const END: Self = Self {
        id: "vanilla:end",
        dimension_type: DimensionType::THE_END,
        dimension: Dimension::END,
        ceiling: false,
        noise_settings: "end",
        biomes: |context| Ok(Box::new(EndBiomeSource::load(context))),
    };

    /// The stems that the crate provides.
    pub const ALL: [Self; 3] = [Self::OVERWORLD, Self::NETHER, Self::END];
}

fn multi_noise(
    context: &BiomeContext<'_>,
    preset: &str,
) -> Result<Box<dyn BiomeProvider>, DataError> {
    Ok(Box::new(MultiNoise::load(context, preset)?))
}
