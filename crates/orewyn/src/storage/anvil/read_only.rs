//! What differs for a world opened read-only: it takes no session lock and refuses writes.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Weak};

use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::lock::{SessionLock, shared_lock};
use crate::storage::anvil::world::WorldFolder;

/// The session lock of a world that is opened to be written, which is created if it is not
/// there. A read-only world must be there already and gets none.
pub(crate) fn open_session(
    locks: &mut BTreeMap<PathBuf, Weak<SessionLock>>,
    folder: &WorldFolder,
    dimension: &str,
    read_only: bool,
    allowed_links: &[PathBuf],
) -> Result<Option<Arc<SessionLock>>, AnvilError> {
    if read_only {
        check_exists(folder, dimension)?;
        return Ok(None);
    }
    std::fs::create_dir_all(folder.root()).map_err(|e| AnvilError::io(folder.root(), e))?;
    shared_lock(locks, folder, allowed_links).map(Some)
}

/// Refuses a write to a world that holds no lock, which is one opened read-only.
pub(crate) fn writable(lock: Option<&Arc<SessionLock>>, world: &str) -> Result<(), String> {
    match lock {
        Some(_) => Ok(()),
        None => Err(format!("world `{world}` is open read-only")),
    }
}

/// A read-only world must be there already: a `level.dat` or region files of the dimension.
fn check_exists(folder: &WorldFolder, dimension: &str) -> Result<(), AnvilError> {
    let region = folder.dimension_dir(dimension)?.join("region");
    if folder.level_dat().is_file() || region.is_dir() {
        return Ok(());
    }
    Err(AnvilError::Invalid(format!(
        "{} is not a world: it has no level.dat and no region folder",
        folder.root().display()
    )))
}
