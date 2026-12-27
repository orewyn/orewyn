//! `FeatureWorld`: terrain chunks and their decoration, for the parity check and for callers
//! that generate whole areas.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::library::Library;

use super::region::Shared;
use crate::vanilla::worldgen::data::{DataError, WorldgenData};

/// The library of each data directory: the block states, the tags and the features read so
/// far depend only on the files, so the worlds of every worker and seed share them
/// ([ADR-0186](../../../../../docs/adr/ADR-0186-tables-are-shared-and-chunks-are-packed.md)).
static LIBRARIES: crate::vanilla::worldgen::shared::Shared<(PathBuf, u64), Library> =
    crate::vanilla::worldgen::shared::Shared::new();

/// The library of a data directory with `tags` on top, read once for every user of them.
///
/// # Errors
/// When the data is missing or malformed.
pub fn library_of(
    vanilla_dir: &Path,
    tags: &orewyn_datapack::Tags,
) -> Result<Arc<Library>, DataError> {
    LIBRARIES.get(&(vanilla_dir.to_path_buf(), tags.from_packs()), || {
        let shared = Arc::new(Shared::load(vanilla_dir, tags)?);
        Ok::<_, DataError>(Library::new(shared, WorldgenData::new(vanilla_dir)))
    })
}
