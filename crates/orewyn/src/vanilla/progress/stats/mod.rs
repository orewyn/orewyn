//! Statistics: one counter store.

mod file;

use std::collections::{BTreeMap, BTreeSet};

use crate::vanilla::progress::Id;

/// What a statistic counts. The key of a counter is a block, item, entity type
/// or custom statistic, depending on the type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StatType {
    /// Blocks mined.
    Mined,
    /// Items crafted.
    Crafted,
    /// Items used.
    Used,
    /// Items broken.
    Broken,
    /// Items picked up.
    PickedUp,
    /// Items dropped.
    Dropped,
    /// Mobs killed.
    Killed,
    /// Deaths by a mob.
    KilledBy,
    /// Vanilla's named counters, such as `minecraft:jump`.
    Custom,
}

impl StatType {
    /// Every type.
    pub const ALL: [Self; 9] = [
        Self::Mined,
        Self::Crafted,
        Self::Used,
        Self::Broken,
        Self::PickedUp,
        Self::Dropped,
        Self::Killed,
        Self::KilledBy,
        Self::Custom,
    ];

    /// The path of the type's identifier.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Mined => "mined",
            Self::Crafted => "crafted",
            Self::Used => "used",
            Self::Broken => "broken",
            Self::PickedUp => "picked_up",
            Self::Dropped => "dropped",
            Self::Killed => "killed",
            Self::KilledBy => "killed_by",
            Self::Custom => "custom",
        }
    }
}

/// A player's counters. Other systems read them; clients are sent the changes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stats {
    counters: BTreeMap<(StatType, Id), i32>,
    dirty: BTreeSet<(StatType, Id)>,
}

impl Stats {
    /// The value of a counter; zero when it was never set.
    #[must_use]
    pub fn get(&self, kind: StatType, key: &Id) -> i32 {
        // ponytail: clones the key to look up; upgrade path: nest the map by type.
        self.counters
            .get(&(kind, key.clone()))
            .copied()
            .unwrap_or(0)
    }

    /// Sets a counter.
    pub fn set(&mut self, kind: StatType, key: &Id, value: i32) {
        self.counters.insert((kind, key.clone()), value);
        self.dirty.insert((kind, key.clone()));
    }

    /// Adds to a counter, stopping at the limits of the type.
    pub fn add(&mut self, kind: StatType, key: &Id, amount: i32) {
        let value = self.get(kind, key).saturating_add(amount);
        self.set(kind, key, value);
    }

    /// Every counter in order of type and key.
    pub fn iter(&self) -> impl Iterator<Item = (StatType, &Id, i32)> {
        self.counters.iter().map(|((t, k), &v)| (*t, k, v))
    }

    /// The counters set since the last call, for the client.
    pub fn take_changes(&mut self) -> Vec<(StatType, Id, i32)> {
        std::mem::take(&mut self.dirty)
            .into_iter()
            .map(|(t, k)| {
                let value = self.get(t, &k);
                (t, k, value)
            })
            .collect()
    }

    /// Makes the next [`Stats::take_changes`] return every counter, which the
    /// statistics screen asks for.
    pub fn mark_all_changed(&mut self) {
        self.dirty = self.counters.keys().cloned().collect();
    }
}
