//! `FixedBiomeSource`: one biome everywhere.

use std::sync::Arc;

use super::BiomeProvider;
use crate::vanilla::worldgen::volume::Volume;

/// The source of a single biome or flat world.
pub struct FixedBiome {
    name: Arc<str>,
    possible: [String; 1],
}

impl FixedBiome {
    /// A source that answers `name` everywhere.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: Arc::from(name),
            possible: [name.to_owned()],
        }
    }
}

impl BiomeProvider for FixedBiome {
    fn biome(&self, _: i32, _: i32, _: i32) -> Arc<str> {
        Arc::clone(&self.name)
    }

    fn grid(&self, volume: &Volume) -> Vec<Arc<str>> {
        vec![Arc::clone(&self.name); volume.size()]
    }

    fn possible(&self) -> &[String] {
        &self.possible
    }
}
