//! Vanilla's `stats/<uuid>.json`.

use serde_json::{Map, Value};

use super::{StatType, Statistics};
use crate::model::identifier::full_id;

/// A statistics file that cannot be read.
#[derive(Debug, thiserror::Error)]
#[error("statistics: {0}")]
pub struct BadStatistics(String);

impl Statistics {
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
                stats.set(kind, &full_id(key), value);
            }
        }
        Ok((stats, dropped))
    }

    /// The player file, as vanilla writes it.
    #[must_use]
    pub fn to_json(&self, data_version: i32) -> String {
        let mut types = Map::new();
        for (kind, name, value) in self.iter() {
            let counters = types
                .entry(format!("minecraft:{}", kind.name()))
                .or_insert_with(|| Value::Object(Map::new()));
            if let Value::Object(counters) = counters {
                counters.insert(name.into_owned(), value.into());
            }
        }
        serde_json::json!({ "stats": types, "DataVersion": data_version }).to_string()
    }
}
