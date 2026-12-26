//! `WorldGenRegion.getRandom()`: one source for each decorated chunk, apart from the source that
//! features are given. `MossyCarpetBlock.placeAt` draws from it.

use super::Region;
use crate::vanilla::worldgen::random::{PositionalFactory, WorldFactory, WorldRandom};

/// The factory of the sources and the source of the chunk being decorated.
#[derive(Default)]
pub struct LevelRandom {
    factory: Option<WorldFactory>,
    source: Option<WorldRandom>,
}

impl Region {
    /// The source of the chunk being decorated; `None` without a factory, as in a synthetic
    /// world.
    pub fn level_random(&mut self) -> Option<&mut WorldRandom> {
        let factory = self.level_random.factory?;
        let (cx, cz) = self.center;
        let source = &mut self.level_random.source;
        Some(source.get_or_insert_with(|| factory.at(cx * 16, 0, cz * 16)))
    }
}
