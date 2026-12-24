//! The provider and how it is loaded.

use std::path::Path;

use orewyn_shared::world::BiomeRegistry;
use orewyn_shared::world::behaviour::BlockView;

use crate::vanilla::blocks::data::{Data, LoadError};
use crate::vanilla::blocks::families::growth::Trees;
use crate::vanilla::blocks::level::World;

/// The vanilla blocks.
pub struct VanillaBlocks {
    pub(super) data: Data,
    pub(super) trees: Trees,
}

impl VanillaBlocks {
    /// Reads the reports and tags of `data/vanilla/<version>`.
    ///
    /// # Errors
    ///
    /// Fails if a report is missing or has another shape.
    pub fn load(vanilla_dir: &Path) -> Result<Self, LoadError> {
        Ok(Self {
            data: Data::load(vanilla_dir)?,
            trees: Trees::load(vanilla_dir)?,
        })
    }

    /// Knows the biomes by their IDs in `biomes`, for the rules that depend on one.
    #[must_use]
    pub fn with_biomes(mut self, biomes: &BiomeRegistry) -> Self {
        self.data.humid = (0..u32::try_from(biomes.len()).unwrap_or(u32::MAX))
            .map(|id| {
                let name = biomes.name(id);
                name.is_some_and(|n| self.data.humid_biomes.contains(n))
            })
            .collect();
        self
    }

    pub(super) fn world<'a>(&'a self, view: &'a dyn BlockView) -> World<'a> {
        World {
            data: &self.data,
            view,
        }
    }
}
