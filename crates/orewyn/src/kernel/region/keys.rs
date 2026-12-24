//! Region keys: a counter in each world.

use crate::model::RegionKey;

/// The next key of a world.
#[derive(Debug, Default, Clone)]
pub(super) struct Keys {
    last: u64,
}

impl Keys {
    /// A new key. Keys start at 1 and are never reused.
    pub(super) fn take(&mut self) -> RegionKey {
        self.last = self.last.saturating_add(1);
        RegionKey(self.last)
    }
}
