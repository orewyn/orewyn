//! Filling a chunk from the noise: the 26.4.1 `NoiseChunk`, `NoiseColumn`, `Aquifer` and
//! `ChunkTerrainBuilder`, and the material rules that decide each solid block (ore veins,
//! bedrock, surface and stone), which 26.4.1 evaluates as one tree.

pub mod aquifer;
mod base_column;
mod biomes;
mod block;
mod bound;
mod buffer;
mod builder;
pub(crate) mod column;
mod fill_chunk;
#[cfg(test)]
mod fill_tests;
mod flat;
mod generator;
mod load_carvers;
pub mod material;
mod noise_chunk;
mod probe;
#[cfg(test)]
mod probe_tests;
mod router;
mod settings;
mod spawn_search;
pub mod surface;

pub use block::Block;
pub use bound::Bound;
pub use buffer::ChunkBuffer;
pub use builder::fill_column;
pub use column::{Cell, NoiseColumn};
pub use fill_chunk::fill_chunk;
pub use generator::TerrainGenerator;
pub use noise_chunk::NoiseChunk;
pub use probe::BiomeProbe;
pub use settings::NoiseSettings;
