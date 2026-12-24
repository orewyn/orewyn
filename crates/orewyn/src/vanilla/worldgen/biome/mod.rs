//! Multi-noise biome placement: the climate parameters of each biome and the search tree
//! that finds the biome nearest to a climate sample.

mod column;
#[cfg(test)]
mod column_tests;
mod end;
mod filter;
mod fixed;
mod parameters;
mod provider;
mod report;
mod search;
mod temperature;
mod tree;
mod zoom;

#[cfg(test)]
mod end_tests;
#[cfg(test)]
mod filter_tests;
#[cfg(test)]
mod tests;

pub use end::{
    END_BARRENS, END_BIOMES, END_HIGHLANDS, END_MIDLANDS, EndBiomeSource, SMALL_END_ISLANDS,
    THE_END,
};
pub use filter::BiomeFilter;
pub use fixed::FixedBiome;
pub use parameters::{Parameter, ParameterPoint, TargetPoint, quantize};
pub use provider::{BiomeContext, BiomeProvider, BiomeSourceFactory, MultiNoise};
pub use search::SearchMemory;
pub use temperature::BiomeTemperature;
pub use tree::BiomeSource;
pub use zoom::{ChunkBiomes, obfuscate_seed};
