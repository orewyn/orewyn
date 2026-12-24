//! The region files of a folder, and which of them stay open.

use super::{HELD_BYTES, OPEN_FILES, Regions};
use crate::storage::anvil::container::{Access, RegionContainer, RegionFormat};
use crate::storage::anvil::error::AnvilError;

impl Regions {
    /// The regions of the files of `format` in the folder, sorted.
    pub(super) fn keys(&self, format: RegionFormat) -> Vec<(i32, i32)> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut keys: Vec<_> = entries
            .flatten()
            .filter_map(|e| format.region_key(&e.file_name().to_string_lossy()))
            .collect();
        keys.sort_unstable();
        keys
    }

    /// The region file, opened on first use; `for_write` creates a missing one in a writable dimension.
    pub(super) fn file(
        &mut self,
        key: (i32, i32),
        for_write: bool,
    ) -> Result<Option<&mut Box<dyn RegionContainer>>, AnvilError> {
        if !self.files.contains_key(&key) {
            let path = self.path(key);
            let access = if self.create && for_write {
                Access::Create
            } else if !path.exists() {
                return Ok(None);
            } else if self.read_only {
                Access::ReadOnly
            } else {
                Access::Write
            };
            let file = self.format.open(&path, access)?;
            self.files.insert(key, (0, file));
        }
        self.uses += 1;
        if let Some((used, _)) = self.files.get_mut(&key) {
            *used = self.uses;
        }
        self.close_oldest();
        Ok(self.files.get_mut(&key).map(|(_, file)| file))
    }

    /// Closes the files that were used longest ago while there are too many, or they hold
    /// too much. The file used last stays.
    fn close_oldest(&mut self) {
        while self.files.len() > 1
            && (self.files.len() > OPEN_FILES || self.held_bytes() > HELD_BYTES)
        {
            let oldest = self.files.iter().min_by_key(|(_, (used, _))| *used);
            let Some(oldest) = oldest.map(|(key, _)| *key) else {
                return;
            };
            self.files.remove(&oldest);
        }
    }

    /// The chunk data that the open region files keep in memory.
    #[must_use]
    pub fn held_bytes(&self) -> usize {
        self.files.values().map(|(_, f)| f.held_bytes()).sum()
    }
}
