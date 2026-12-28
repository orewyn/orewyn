//! The structures that structure blocks saved: in the world's `generated` folder, and in
//! memory for those that redstone saved.

use std::path::{Path, PathBuf};

use orewyn_datapack::{Found, read_file};

use super::{Folder, MAX_STRUCTURE_FILE, file};
use crate::storage::anvil::structure_bytes;

/// Where a world's folder keeps the structure `id`.
pub(super) fn path(id: &str) -> Option<PathBuf> {
    file(Path::new("generated"), id, "structure", "nbt")
}

impl Folder {
    /// The file at `path` of the world's folder, if the world is saved and has it.
    pub(super) fn world_file(&self, path: &Path) -> Option<Found> {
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
}
