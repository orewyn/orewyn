//! The numbers of the statistics: their registry IDs, which packets carry and a player's
//! counters are kept by ([ADR-3862](../../../../../docs/adr/ADR-3862-statistics-are-counted-by-number.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use super::StatType;

/// The registry IDs of statistics.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatIds {
    /// The ID of each type.
    pub types: BTreeMap<StatType, i32>,
    /// The keys of each type, by the type that uses them.
    pub keys: BTreeMap<StatType, Arc<StatKeys>>,
}

/// The blocks, items, entity types or custom statistics of one registry, both ways.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatKeys {
    ids: BTreeMap<Arc<str>, i32>,
    names: BTreeMap<i32, Arc<str>>,
}

impl FromIterator<(String, i32)> for StatKeys {
    fn from_iter<I: IntoIterator<Item = (String, i32)>>(entries: I) -> Self {
        let mut keys = Self::default();
        for (name, id) in entries {
            let name: Arc<str> = name.into();
            keys.names.insert(id, Arc::clone(&name));
            keys.ids.insert(name, id);
        }
        keys
    }
}

impl StatIds {
    /// The type ID and key ID of a statistic, if the registries have both.
    #[must_use]
    pub fn of(&self, kind: StatType, key: &str) -> Option<(i32, i32)> {
        Some((*self.types.get(&kind)?, self.number(kind, key)?))
    }

    /// How many IDs the keys of `kind` span, from zero to the highest.
    #[must_use]
    pub fn count(&self, kind: StatType) -> usize {
        let last = self
            .keys
            .get(&kind)
            .and_then(|k| k.names.keys().next_back());
        last.and_then(|&id| usize::try_from(id).ok())
            .map_or(0, |id| id + 1)
    }

    /// The ID of a key of `kind`.
    #[must_use]
    pub fn number(&self, kind: StatType, key: &str) -> Option<i32> {
        self.keys.get(&kind)?.ids.get(key).copied()
    }

    /// The identifier of the key of `kind` that has the ID `number`. It is shared, so a
    /// clone copies no text.
    #[must_use]
    pub fn name(&self, kind: StatType, number: i32) -> Option<&Arc<str>> {
        self.keys.get(&kind)?.names.get(&number)
    }
}
