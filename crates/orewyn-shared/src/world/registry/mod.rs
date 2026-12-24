//! The block state and biome registries.

mod biomes;
mod blocks;
mod dried;
#[cfg(feature = "report")]
mod report;

pub use biomes::BiomeRegistry;
pub use blocks::{BlockRegistry, Properties, StateInfo};
