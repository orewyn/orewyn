//! A table of the book again, after a plugin's edit.

use std::collections::BTreeMap;

use orewyn_shared::world::loot::Refused;
use serde_json::{Value, json};

use super::Edit;
use crate::vanilla::loot::item::Id;
use crate::vanilla::loot::tables::LootTables;

/// Puts the table that vanilla's JSON and the edits give into `tables`.
pub(super) fn rebuild(
    tables: &mut LootTables,
    table: &Id,
    vanilla: Option<&Value>,
    edits: &BTreeMap<String, Edit>,
) -> Result<(), Refused> {
    let whole = edits.values().rev().find_map(|e| e.whole.as_ref());
    let Some(mut json) = whole.or(vanilla).cloned() else {
        if edits.values().any(|e| !e.pools.is_empty()) {
            return Err(format!("there is no loot table `{table}`"));
        }
        tables.remove(table);
        return Ok(());
    };
    let added: Vec<&Value> = edits.values().flat_map(|e| e.pools.values()).collect();
    if !added.is_empty() {
        let Some(map) = json.as_object_mut() else {
            return Err(format!("{table}: a table is a JSON object"));
        };
        let pools = map.entry("pools").or_insert_with(|| json!([]));
        let Some(pools) = pools.as_array_mut() else {
            return Err(format!("{table}: `pools` is not a list"));
        };
        pools.extend(added.into_iter().cloned());
    }
    tables.put(table, &json).map_err(|e| e.to_string())
}
