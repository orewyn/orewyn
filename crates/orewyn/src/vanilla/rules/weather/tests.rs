use crate::vanilla::worldgen::biome::BiomeTemperature;
use crate::vanilla::worldgen::random::LegacyRandom;

use super::*;
use crate::vanilla::rules::BlockPos;

mod ground;

fn random() -> LegacyRandom {
    LegacyRandom::new(42)
}
