//! The numbers that statistics have on the wire.

use std::collections::BTreeMap;

use super::StatType;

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
