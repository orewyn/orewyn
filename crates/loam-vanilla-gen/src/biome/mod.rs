//! Multi-noise biome placement: the climate parameters of each biome and the search tree
//! that finds the biome nearest to a climate sample.

mod end;
mod parameters;
mod provider;
mod temperature;
mod tree;
mod zoom;

#[cfg(test)]
mod end_tests;
#[cfg(test)]
mod tests;

pub use end::{
    END_BARRENS, END_BIOMES, END_HIGHLANDS, END_MIDLANDS, EndBiomeSource, SMALL_END_ISLANDS,
    THE_END,
};
pub use parameters::{Parameter, ParameterPoint, TargetPoint, quantize};
pub use provider::{BiomeContext, BiomeProvider, BiomeSourceFactory, MultiNoise};
pub use temperature::BiomeTemperature;
pub use tree::{BiomeSource, SearchMemory};
pub use zoom::{ChunkBiomes, obfuscate_seed};
