//! Multi-noise biome placement: the climate parameters of each biome and the search tree
//! that finds the biome nearest to a climate sample.

mod parameters;
mod temperature;
mod tree;
mod zoom;

#[cfg(test)]
mod tests;

pub use parameters::{Parameter, ParameterPoint, TargetPoint, quantize};
pub use temperature::BiomeTemperature;
pub use tree::{BiomeSource, SearchMemory};
pub use zoom::{ChunkBiomes, obfuscate_seed};
