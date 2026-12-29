//! What each plugin has used of its limits for one tick. It counts by tick, so what the
//! kernel takes in the middle of one gives nobody a new share.

use std::collections::{BTreeMap, BTreeSet};

use crate::kernel::store::EntityId;

/// A limit that a plugin has for each tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Limit {
    Data,
    Blocks,
    Explosions,
    Causes,
    Fetch,
    Searches,
    /// Claims and releases of points of interest.
    Holds,
    Stored,
    Items,
    Restored,
    BlockEntities,
    Maps,
    MapChanges,
    Tests,
    WorldSounds,
}

/// The uses of this tick.
#[derive(Debug, Default)]
pub(super) struct Share {
    used: BTreeMap<(String, Limit), (usize, usize)>,
    /// The sound calls: by plugin and player.
    pub(super) sounds: BTreeMap<(String, EntityId), u32>,
    /// The plugins whose ask to be woken waits.
    pub(super) woken: BTreeSet<String>,
}

impl Share {
    /// What a plugin has used of a limit: how often, and how many bytes.
    pub(super) fn used(&self, plugin: &str, limit: Limit) -> (usize, usize) {
        let key = (plugin.to_owned(), limit);
        self.used.get(&key).copied().unwrap_or_default()
    }

    /// Counts a use. The caller has checked that there is room for it.
    pub(super) fn record(&mut self, plugin: &str, limit: Limit, count: usize, bytes: usize) {
        let used = self.used.entry((plugin.to_owned(), limit)).or_default();
        used.0 += count;
        used.1 += bytes;
    }
}
