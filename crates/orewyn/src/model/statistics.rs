//! A player's statistics: one counter store, and vanilla's `stats/<uuid>.json`
//! ([ADR-0286](../../../../docs/adr/ADR-0286-statistics-travel-with-the-player-data.md)).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// What a statistic counts. The key of a counter is a block, item, entity type
/// or custom statistic, depending on the type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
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

    /// The registry that the keys of the type come from.
    #[must_use]
    pub fn key_registry(self) -> &'static str {
        match self {
            Self::Mined => "minecraft:block",
            Self::Crafted | Self::Used | Self::Broken | Self::PickedUp | Self::Dropped => {
                "minecraft:item"
            }
            Self::Killed | Self::KilledBy => "minecraft:entity_type",
            Self::Custom => "minecraft:custom_stat",
        }
    }
}

/// The counter and the value of one statistic.
pub type Stat = (StatType, String, i32);

/// The registry IDs that statistics have in packets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatIds {
    /// The ID of each type.
    pub types: BTreeMap<StatType, i32>,
    /// The ID of each key, by the type that uses it.
    pub keys: BTreeMap<StatType, std::sync::Arc<BTreeMap<String, i32>>>,
}

impl StatIds {
    /// The type ID and key ID of a statistic, if the registries have both.
    #[must_use]
    pub fn of(&self, kind: StatType, key: &str) -> Option<(i32, i32)> {
        Some((*self.types.get(&kind)?, *self.keys.get(&kind)?.get(key)?))
    }
}

/// A player's counters, by type and full identifier.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Statistics {
    /// Persistent maps, so that [`Statistics::frozen`] copies a pointer.
    counters: imbl::OrdMap<StatType, imbl::OrdMap<String, i32>>,
    /// What changed since the client last asked.
    #[serde(skip)]
    changed: BTreeMap<StatType, BTreeSet<String>>,
}

/// A statistics file that cannot be read.
#[derive(Debug, thiserror::Error)]
#[error("statistics: {0}")]
pub struct BadStatistics(String);

impl Statistics {
    /// The value of a counter; zero when it was never set.
    #[must_use]
    pub fn get(&self, kind: StatType, key: &str) -> i32 {
        let of_kind = self.counters.get(&kind);
        of_kind.and_then(|m| m.get(key)).copied().unwrap_or(0)
    }

    /// Adds to a counter, stopping at the limits of the type. Allocates only for
    /// a counter that is new or unchanged, and for the first change after a view
    /// took the counters, as `play_time` counts every tick.
    pub fn add(&mut self, kind: StatType, key: &str, amount: i32) {
        let of_kind = self.counters.entry(kind).or_default();
        if let Some(value) = of_kind.get_mut(key) {
            *value = value.saturating_add(amount);
        } else {
            of_kind.insert(key.to_owned(), amount);
        }
        let changed = self.changed.entry(kind).or_default();
        if !changed.contains(key) {
            changed.insert(key.to_owned());
        }
    }

    /// The counters as they stand, which later changes leave alone.
    #[cfg(feature = "instance")]
    pub(crate) fn frozen(&self) -> Self {
        Self {
            counters: self.counters.clone(),
            changed: BTreeMap::new(),
        }
    }

    /// Whether no counter changed since `held` was frozen from these.
    #[cfg(feature = "instance")]
    pub(crate) fn unchanged_since(&self, held: &Self) -> bool {
        self.counters.ptr_eq(&held.counters)
    }

    /// Puts a counter back to zero.
    pub fn reset(&mut self, kind: StatType, key: &str) {
        let value = self.get(kind, key);
        if value != 0 {
            self.add(kind, key, value.saturating_neg());
        }
    }

    /// Every counter in order of type and key.
    pub fn iter(&self) -> impl Iterator<Item = (StatType, &str, i32)> {
        self.counters
            .iter()
            .flat_map(|(&t, m)| m.iter().map(move |(k, &v)| (t, k.as_str(), v)))
    }

    /// The counters changed since the last call, for the client.
    pub fn take_changes(&mut self) -> Vec<Stat> {
        std::mem::take(&mut self.changed)
            .into_iter()
            .flat_map(|(t, keys)| keys.into_iter().map(move |k| (t, k)))
            .map(|(t, k)| {
                let value = self.get(t, &k);
                (t, k, value)
            })
            .collect()
    }

    /// Makes the next [`Statistics::take_changes`] return every counter, as
    /// vanilla does for a player who joins.
    pub fn mark_all_changed(&mut self) {
        self.changed = self
            .counters
            .iter()
            .map(|(&t, m)| (t, m.keys().cloned().collect()))
            .collect();
    }

    /// Reads a player file. A statistic type that does not exist is dropped, as
    /// vanilla does, and returned with the store.
    ///
    /// # Errors
    ///
    /// Fails when the text is not such a file.
    pub fn from_json(text: &str) -> Result<(Self, Vec<String>), BadStatistics> {
        let file: Value = serde_json::from_str(text).map_err(|e| BadStatistics(e.to_string()))?;
        let mut stats = Self::default();
        let mut dropped = Vec::new();
        let Some(types) = file.get("stats") else {
            return Ok((stats, dropped));
        };
        let bad = |what: &str| BadStatistics(format!("{what} is not as vanilla writes it"));
        for (type_name, counters) in types.as_object().ok_or_else(|| bad("`stats`"))? {
            let full = full_id(type_name);
            let Some(kind) = StatType::ALL
                .into_iter()
                .find(|t| full.strip_prefix("minecraft:") == Some(t.name()))
            else {
                dropped.push(type_name.clone());
                continue;
            };
            for (key, value) in counters.as_object().ok_or_else(|| bad(type_name))? {
                let value = value
                    .as_i64()
                    .and_then(|v| i32::try_from(v).ok())
                    .ok_or_else(|| bad(key))?;
                let of_kind = stats.counters.entry(kind).or_default();
                of_kind.insert(full_id(key), value);
            }
        }
        Ok((stats, dropped))
    }

    /// The player file, as vanilla writes it.
    #[must_use]
    pub fn to_json(&self, data_version: i32) -> String {
        let types: Map<String, Value> = self
            .counters
            .iter()
            .map(|(kind, m)| {
                let counters = m.iter().map(|(k, &v)| (k.clone(), v.into())).collect();
                (
                    format!("minecraft:{}", kind.name()),
                    Value::Object(counters),
                )
            })
            .collect();
        serde_json::json!({ "stats": types, "DataVersion": data_version }).to_string()
    }
}

/// `stick` is `minecraft:stick`.
fn full_id(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}
