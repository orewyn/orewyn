//! The registries and tags that every region of a world shares.

use std::path::Path;

use super::super::heightmap::HeightPredicates;
use super::super::registry::StateRegistry;
use super::super::tags::Tags;
use crate::vanilla::worldgen::data::DataError;

/// What the region shares between chunks.
pub struct Shared {
    /// The block states.
    pub registry: StateRegistry,
    /// The block tags.
    pub blocks: Tags,
    /// The fluid tags.
    pub fluids: Tags,
    /// The heightmap predicates.
    pub heights: HeightPredicates,
}

impl Shared {
    /// Reads the registry and the tags of the extracted data in `vanilla_dir`.
    ///
    /// # Errors
    /// When a report is missing or malformed.
    pub fn load(vanilla_dir: &Path) -> Result<Self, DataError> {
        let registry = StateRegistry::load(vanilla_dir)?;
        let blocks = Tags::load(vanilla_dir, "block");
        let fluids = Tags::load(vanilla_dir, "fluid");
        let heights = HeightPredicates::new(&registry, &blocks);
        Ok(Self {
            registry,
            blocks,
            fluids,
            heights,
        })
    }
}
