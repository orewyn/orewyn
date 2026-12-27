//! The table that a plugin's edits lie on: that of the packs, else vanilla's.

use std::path::Path;

use orewyn_shared::world::loot::Refused;
use serde_json::Value;

use super::State;
use crate::vanilla::loot::item::id;

impl State {
    /// The JSON of `table` under the edits, if there is one.
    pub(super) fn vanilla_json(&self, dir: &Path, table: &str) -> Result<Option<Value>, Refused> {
        let table = id(table);
        if let Some(changed) = self.tables.changed.get(&table) {
            return Ok(changed.clone());
        }
        let (space, path) = table.split_once(':').unwrap_or_default();
        // Only plain names: the ID becomes a file path.
        let plain = |part: &str| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'))
        };
        if space != "minecraft" || !path.split('/').all(plain) {
            return Ok(None);
        }
        let file = dir.join("data/minecraft/loot_table");
        let file = file.join(format!("{path}.json"));
        match std::fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|e| format!("{table}: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{table}: {e}")),
        }
    }
}
