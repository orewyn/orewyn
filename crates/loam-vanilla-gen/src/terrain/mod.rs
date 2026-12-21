//! Filling a chunk from the noise: the 26.4.1 `NoiseChunk`, `NoiseColumn`, `Aquifer` and
//! `ChunkTerrainBuilder`, and the material rules that decide each solid block (ore veins,
//! bedrock, surface and stone), which 26.4.1 evaluates as one tree.

pub mod aquifer;
mod block;
mod bound;
pub(crate) mod column;
pub mod material;
pub mod surface;

pub use block::Block;
pub use bound::Bound;
pub use column::{Cell, NoiseColumn};
