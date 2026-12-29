//! The region files of a folder, and which of them stay open.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};

use super::{HELD_BYTES, OPEN_FILES, Regions};
use crate::container::{Access, RegionContainer};
use crate::error::AnvilError;
use orewyn_storage::region::region_key;

/// One open region file and its lock.
pub(crate) type Shared = Arc<Mutex<Box<dyn RegionContainer>>>;

/// The open files of a dimension.
#[derive(Debug, Default)]
pub(super) struct OpenFiles {
    /// Each open file with the count of `uses` when it was last used.
    files: BTreeMap<(i32, i32), (u64, Shared)>,
    uses: u64,
}

pub(super) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic in another thread leaves the data as it was written: carry on.
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl OpenFiles {
    pub(super) fn len(&self) -> usize {
        self.files.len()
    }

    /// Closes the files that were used longest ago while there are too many, or they hold
    /// too much. A file that someone uses stays: a second handle on it would give out its
    /// sectors twice. Only `file` hands out handles, under the lock of this list.
    fn close_oldest(&mut self) {
        while self.files.len() > OPEN_FILES || self.held_bytes() > HELD_BYTES {
            let unused = self
                .files
                .iter()
                .filter(|(_, (_, file))| Arc::strong_count(file) == 1);
            let oldest = unused.min_by_key(|(_, (used, _))| *used);
            let Some(oldest) = oldest.map(|(key, _)| *key) else {
                return;
            };
            self.files.remove(&oldest);
        }
    }

    /// The chunk data that the open files keep in memory. A file that is being read or
    /// written is not counted.
    fn held_bytes(&self) -> usize {
        let held = |(_, file): &(u64, Shared)| match file.try_lock() {
            Ok(file) => file.held_bytes(),
            Err(TryLockError::Poisoned(file)) => file.into_inner().held_bytes(),
            Err(TryLockError::WouldBlock) => 0,
        };
        self.files.values().map(held).sum()
    }
}

impl Regions {
    /// The regions of the files of `extension` in the folder, sorted.
    pub(super) fn keys(&self, extension: &str) -> Vec<(i32, i32)> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut keys: Vec<_> = entries
            .flatten()
            .filter_map(|e| region_key(&e.file_name().to_string_lossy(), extension))
            .collect();
        keys.sort_unstable();
        keys
    }

    /// The region file, opened on first use; `for_write` creates a missing one in a writable
    /// dimension.
    // ponytail: a file is opened under the lock of the list, which for a Linear region reads
    // it whole. Upgrade path: a cell for each file that its first user fills.
    pub(super) fn file(
        &self,
        key: (i32, i32),
        for_write: bool,
    ) -> Result<Option<Shared>, AnvilError> {
        let mut open = lock(&self.files);
        open.uses += 1;
        let uses = open.uses;
        let file = if let Some((used, file)) = open.files.get_mut(&key) {
            *used = uses;
            Arc::clone(file)
        } else {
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
            let file = Arc::new(Mutex::new((self.format.open)(&path, access)?));
            open.files.insert(key, (uses, Arc::clone(&file)));
            file
        };
        open.close_oldest();
        Ok(Some(file))
    }

    /// The chunk data that the open region files keep in memory.
    #[must_use]
    pub fn held_bytes(&self) -> usize {
        lock(&self.files).held_bytes()
    }
}
