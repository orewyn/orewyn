//! Filling a chunk from the noise: the 26.4.1 `NoiseChunk`, `NoiseColumn`, `Aquifer` and
//! `ChunkTerrainBuilder`, and the material rules that decide each solid block (ore veins,
//! bedrock, surface and stone), which 26.4.1 evaluates as one tree.

pub mod aquifer;
mod block;
mod bound;
mod buffer;
mod builder;
pub(crate) mod column;
pub mod material;
mod noise_chunk;
pub mod surface;

pub use block::Block;
pub use bound::Bound;
pub use buffer::ChunkBuffer;
pub use builder::fill_column;
pub use column::{Cell, NoiseColumn};
pub use noise_chunk::NoiseChunk;
