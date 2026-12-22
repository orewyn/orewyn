//! What a read-only open asks of a folder.

use crate::error::AnvilError;
use crate::world::WorldFolder;

/// A read-only world must be there already: a `level.dat` or region files of the dimension.
pub(crate) fn check_exists(folder: &WorldFolder, dimension: &str) -> Result<(), AnvilError> {
    let region = folder.dimension_dir(dimension)?.join("region");
    if folder.level_dat().is_file() || region.is_dir() {
        return Ok(());
    }
    Err(AnvilError::Invalid(format!(
        "{} is not a world: it has no level.dat and no region folder",
        folder.root().display()
    )))
}
