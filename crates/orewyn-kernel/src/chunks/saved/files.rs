//! The files of saved worlds.

use std::path::{Path, PathBuf};

use super::{Record, SavedWorlds};

/// The file that records how a saved world is made. Only a folder with it is listed, copied
/// or deleted.
pub(super) const RECORD: &str = "orewyn-world.toml";
/// The lock of the storage that holds a world open; never copied.
const LOCK: &str = "session.lock";

/// The IDs of the folders with a record.
pub(super) fn scan(folder: &Path) -> Vec<String> {
    let names = |dir: &Path| {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter_map(|e| e.file_name().into_string().ok())
            .collect::<Vec<_>>()
    };
    let mut ids = Vec::new();
    for namespace in names(folder) {
        let dir = folder.join(&namespace);
        for name in names(&dir) {
            let id = format!("{namespace}:{name}");
            if super::valid_saved_id(&id) && dir.join(&name).join(RECORD).is_file() {
                ids.push(id);
            }
        }
    }
    ids
}

/// The path with its links followed, or made absolute when it is not there.
pub(super) fn real(path: &Path) -> PathBuf {
    std::fs::canonicalize(path)
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_path_buf())
}

pub(super) fn remove(dir: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name() == RECORD {
            continue;
        }
        if entry.file_type()?.is_dir() {
            std::fs::remove_dir_all(entry.path())?;
        } else {
            std::fs::remove_file(entry.path())?;
        }
    }
    std::fs::remove_dir_all(dir)
}

/// Copies a folder without its record and lock. Links are left out, so that nothing outside
/// the folder is read.
pub(super) fn copy_files(from: &Path, to: &Path) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("cannot copy {}: {e}", from.display());
    std::fs::create_dir_all(to).map_err(failed)?;
    for entry in std::fs::read_dir(from).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let kind = entry.file_type().map_err(failed)?;
        let name = entry.file_name();
        if kind.is_dir() {
            copy_files(&entry.path(), &to.join(&name))?;
        } else if kind.is_file() && name != RECORD && name != LOCK {
            std::fs::copy(entry.path(), to.join(&name)).map_err(failed)?;
        }
    }
    Ok(())
}

impl SavedWorlds {
    /// Records the spawn point of a saved world; any other world is left alone.
    ///
    /// # Errors
    ///
    /// The file cannot be written.
    pub(crate) fn set_spawn(
        &mut self,
        id: &str,
        spawn: [f64; 3],
        rotation: [f32; 2],
    ) -> Result<(), String> {
        let Some(mut record) = self.worlds.get(id).cloned() else {
            return Ok(());
        };
        record.spawn = spawn;
        record.rotation = rotation;
        self.add(id, record)
    }

    pub(super) fn write(&self, id: &str, record: &Record) -> Result<(), String> {
        if !self.writes {
            return Ok(());
        }
        let path = self.dir(id)?.join(RECORD);
        let text = toml::to_string(record).map_err(|e| e.to_string())?;
        std::fs::write(&path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
    }
}
