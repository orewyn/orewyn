//! The block state and biome registries.

mod biomes;
mod blocks;
#[cfg(feature = "report")]
mod report;

pub use biomes::BiomeRegistry;
pub use blocks::{BlockRegistry, Properties, StateInfo};
