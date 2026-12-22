//! The material conditions of the surface rules.

mod basic;
mod gradient;
mod noise_threshold;
mod stone_depth;

pub use basic::{AbovePreliminarySurface, Biome, Hole, Not, Steep, Temperature, Water, YAbove};
pub use gradient::VerticalGradient;
pub use noise_threshold::NoiseThreshold;
pub use stone_depth::StoneDepth;
