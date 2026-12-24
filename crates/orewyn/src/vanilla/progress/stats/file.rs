//! Vanilla's `stats/<uuid>.json`.

use serde_json::{Map, Value};

use super::{StatType, Stats};
use crate::vanilla::progress::{DATA_VERSION, Error, Id};

impl Stats {
    /// Reads a player file. A statistic type that does not exist is dropped, as
    /// vanilla does, and returned with the store.
    ///
    /// # Errors
    ///
    /// Fails when the text is not such a file.
    pub fn from_json(text: &str) -> Result<(Self, Vec<String>), Error> {
        let file: Value = serde_json::from_str(text).map_err(|source| Error::Json {
            context: "statistics".into(),
            source,
        })?;
        let mut stats = Self::default();
        let mut dropped = Vec::new();
        let Some(types) = file.get("stats") else {
            return Ok((stats, dropped));
        };
        let bad = |what: &str| Error::invalid("statistics", what.to_owned());
        for (type_name, counters) in types.as_object().ok_or_else(|| bad("`stats`"))? {
            let id = Id::parse(type_name)?;
            let Some(kind) = StatType::ALL
                .into_iter()
                .find(|t| id.as_str().strip_prefix("minecraft:") == Some(t.name()))
            else {
                dropped.push(type_name.clone());
                continue;
            };
            for (key, value) in counters.as_object().ok_or_else(|| bad(type_name))? {
                let value = value
                    .as_i64()
                    .and_then(|v| i32::try_from(v).ok())
                    .ok_or_else(|| bad(key))?;
                stats.counters.insert((kind, Id::parse(key)?), value);
            }
        }
        Ok((stats, dropped))
    }

    /// The player file, as vanilla writes it.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut types: Map<String, Value> = Map::new();
        for (kind, key, value) in self.iter() {
            let entry = types
                .entry(format!("minecraft:{}", kind.name()))
                .or_insert_with(|| Value::Object(Map::new()));
            if let Some(map) = entry.as_object_mut() {
                map.insert(key.as_str().to_owned(), value.into());
            }
        }
        serde_json::json!({ "stats": types, "DataVersion": DATA_VERSION }).to_string()
    }
}
