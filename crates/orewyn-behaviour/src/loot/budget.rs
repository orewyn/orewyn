//! What reading the files of packs may cost. Vanilla's files are not counted.

use std::cell::Cell;

use crate::vanilla::loot::error::LootError;

/// The bytes that one load may copy and list for files of packs (CWE-400).
const MAX_COPIED: usize = 16 << 20;
/// The deepest that conditions and functions nest, through names too, so that reading
/// them cannot fill the stack (CWE-674).
const MAX_NESTED: usize = 96;

#[derive(Debug)]
pub(crate) struct Budget {
    left: Cell<usize>,
    depth: Cell<usize>,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            left: Cell::new(MAX_COPIED),
            depth: Cell::new(0),
        }
    }
}

impl Budget {
    /// Takes `bytes` of what is left.
    pub(crate) fn charge(&self, bytes: usize, at: &str) -> Result<(), LootError> {
        let left = self.left.get().checked_sub(bytes);
        let left = left.ok_or_else(|| LootError::invalid(at, "too much is copied"))?;
        self.left.set(left);
        Ok(())
    }

    pub(crate) fn left(&self) -> usize {
        self.left.get()
    }

    /// Runs `read` one level further in.
    pub(crate) fn nested<T>(
        &self,
        at: &str,
        read: impl FnOnce() -> Result<T, LootError>,
    ) -> Result<T, LootError> {
        let depth = self.depth.get();
        if depth >= MAX_NESTED {
            return Err(LootError::invalid(at, "nested too deep"));
        }
        self.depth.set(depth + 1);
        let out = read();
        self.depth.set(depth);
        out
    }
}
