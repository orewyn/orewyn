//! The registries and tags that every region of a world shares.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::super::heightmap::HeightPredicates;
use super::super::registry::StateRegistry;
use super::super::tags::Tags;
use crate::vanilla::worldgen::data::DataError;

/// The block states of each data directory. They depend only on the files, not on the tags, so
/// whoever holds them shares them, also after the library that read them is gone
/// ([ADR-2688](../../../../../../docs/adr/ADR-2688-one-block-state-table-for-a-data-directory.md)).
static REGISTRIES: crate::vanilla::worldgen::shared::Shared<PathBuf, StateRegistry> =
    crate::vanilla::worldgen::shared::Shared::new();

/// What the region shares between chunks.
pub struct Shared {
    /// The block states, which block behaviour holds too.
    pub registry: Arc<StateRegistry>,
    /// The block tags.
    pub blocks: Tags,
    /// The fluid tags.
    pub fluids: Tags,
    /// The heightmap predicates.
    pub heights: HeightPredicates,
}

impl Shared {
    /// Reads the registry of the extracted data in `vanilla_dir`, and takes the tags of `tags`.
    ///
    /// # Errors
    /// When a report is missing or malformed.
    pub fn load(vanilla_dir: &Path, tags: &orewyn_datapack::Tags) -> Result<Self, DataError> {
        let load = || StateRegistry::load(vanilla_dir);
        let registry = REGISTRIES.get(&vanilla_dir.to_path_buf(), load)?;
        let blocks = Tags::of(tags, "block");
        let fluids = Tags::of(tags, "fluid");
        let heights = HeightPredicates::new(&registry, &blocks);
        Ok(Self {
            registry,
            blocks,
            fluids,
            heights,
        })
    }
}
