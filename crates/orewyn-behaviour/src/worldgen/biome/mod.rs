//! Multi-noise biome placement: the climate parameters of each biome and the search tree
//! that finds the biome nearest to a climate sample.

mod temperature;
mod zoom;

pub use temperature::BiomeTemperature;
pub(crate) use temperature::biome_info_noise;

pub use zoom::{ChunkBiomes, obfuscate_seed};
