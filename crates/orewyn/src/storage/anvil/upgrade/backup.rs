//! The originals of the files that an upgrade changes, in `<world>/upgrade-backup/<version>/`.
//! A file is copied once, before the first change, so a second run keeps the first copy.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::region::external_files;
use crate::storage::file::create_fresh;

/// The folder of the backups inside a world.
const FOLDER: &str = "upgrade-backup";

/// The backup of one world for data of one `DataVersion`.
#[derive(Debug, Clone)]
pub struct Backup {
    world: PathBuf,
    dir: PathBuf,
}

impl Backup {
    /// The backup of the world at `world` for data that `from` wrote.
    #[must_use]
    pub fn new(world: &Path, from: i32) -> Self {
        Self {
            world: world.to_path_buf(),
            dir: world.join(FOLDER).join(from.to_string()),
        }
    }

    /// Where the backup of `relative` is.
    #[must_use]
    pub fn path(&self, relative: &Path) -> PathBuf {
        self.dir.join(relative)
    }

    /// Copies `file`, which is inside the world, unless it has a copy or does not exist.
    /// A region file takes the `.mcc` files of its oversized chunks with it.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be copied.
    pub fn keep(&self, file: &Path) -> Result<(), AnvilError> {
        let Ok(relative) = file.strip_prefix(&self.world) else {
            return Err(AnvilError::Invalid(format!(
                "{} is not inside the world",
                file.display()
            )));
        };
        let to = self.path(relative);
        if to.exists() || !file.exists() {
            return Ok(());
        }
        // The region file goes last: its copy says that the backup is whole.
        for external in external_files(file).filter(|f| f.exists()) {
            self.keep(&external)?;
        }
        copy_file(file, &to)
    }

    /// Removes every backup of the world at `world`.
    ///
    /// # Errors
    ///
    /// Fails if the folder cannot be removed.
    pub fn remove_all(world: &Path) -> Result<(), AnvilError> {
        let dir = world.join(FOLDER);
        if !dir.exists() {
            return Ok(());
        }
        std::fs::remove_dir_all(&dir).map_err(|e| AnvilError::io(&dir, e))
    }
}

/// Copies a file through a temporary name, so that a half copy is never taken for a backup.
fn copy_file(from: &Path, to: &Path) -> Result<(), AnvilError> {
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| AnvilError::io(dir, e))?;
    }
    let tmp = to.with_extension("partial");
    File::open(from)
        .and_then(|mut from| io::copy(&mut from, &mut create_fresh(&tmp)?))
        .map_err(|e| AnvilError::io(from, e))?;
    std::fs::rename(&tmp, to).map_err(|e| AnvilError::io(to, e))
}

/// Copies a file or a folder with all it holds.
pub(super) fn copy_tree(from: &Path, to: &Path) -> Result<(), AnvilError> {
    if !from.is_dir() {
        return copy_file(from, to);
    }
    std::fs::create_dir_all(to).map_err(|e| AnvilError::io(to, e))?;
    for entry in std::fs::read_dir(from).map_err(|e| AnvilError::io(from, e))? {
        let entry = entry.map_err(|e| AnvilError::io(from, e))?;
        copy_tree(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}
