//! The structures that structure blocks saved: in the world's `generated` folder, and in
//! memory for those that redstone saved, and for all of them in a replay.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use orewyn_datapack::{Found, read_file};

use super::{Folder, MAX_STRUCTURE_FILE, file};
use crate::model::{GameTests, Structure};
use crate::storage::anvil::{structure_bytes, write_structure};

/// The files that a replay holds instead of writing them.
pub(super) type Held = Mutex<Option<BTreeMap<PathBuf, Vec<u8>>>>;

/// Where a world's folder keeps the structure `id`.
pub(super) fn path(id: &str) -> Option<PathBuf> {
    file(Path::new("generated"), id, "structure", "nbt")
}

impl Folder {
    /// The file at `path` of the world's folder, if the world is saved and has it.
    pub(super) fn world_file(&self, path: &Path) -> Option<Found> {
        if let Some(bytes) = self.held().as_ref().and_then(|h| h.get(path)) {
            return Some(Ok(bytes.clone()));
        }
        read_file(&self.world.as_ref()?.join(path), MAX_STRUCTURE_FILE)
    }

    /// The structure `id` as the bytes of its file, if a block saved it.
    pub(super) fn saved_bytes(&self, id: &str) -> Option<Result<Vec<u8>, String>> {
        // Encoded outside the lock.
        let kept = self.kept().get(id).cloned();
        let found = match kept {
            Some(kept) => structure_bytes(&kept, self.data_version),
            None => self.world_file(&path(id)?)?,
        };
        Some(found.map_err(|e| e.to_string()))
    }

    /// Saves the structure `id` in the world's folder. False where it cannot be saved.
    pub(super) fn save_file(&self, id: &str, structure: &Structure) -> bool {
        let world = self.world.as_ref();
        let target = world.zip(path(id));
        let Some((world, path)) = target else {
            return false;
        };
        // The file holds it from now on.
        self.forget(id);
        if self.read_only {
            return false;
        }
        let written = match self.held().as_mut() {
            Some(held) => structure_bytes(structure, self.data_version)
                .map(|bytes| drop(held.insert(path, bytes)))
                .map_err(|e| e.to_string()),
            None => write_structure(&world.join(path), structure, self.data_version)
                .map_err(|e| e.to_string()),
        };
        written
            .inspect_err(|e| {
                tracing::warn!(
                minecraft.structure.id = %id,
                exception.message = %e,
                "a test structure was not read");
            })
            .is_ok()
    }

    /// From now on a save is held in memory and no file is written.
    pub(super) fn hold_saves(&self) {
        self.held().get_or_insert_default();
    }

    fn held(&self) -> MutexGuard<'_, Option<BTreeMap<PathBuf, Vec<u8>>>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
