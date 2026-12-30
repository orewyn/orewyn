//! Reading one block of `blocks.json`.

use crate::vanilla::worldgen::math::java;
use serde::Deserialize;
use serde_json::Value;

use super::BlockInfo;
use crate::vanilla::worldgen::data::DataError;

/// One block of `blocks.json`. Each is read on its own, so no tree of the whole file is built
/// ([ADR-0186](../../../../../../docs/adr/ADR-0186-tables-are-shared-and-chunks-are-packed.md)).
#[derive(Deserialize)]
#[serde(try_from = "Value")]
pub(in crate::worldgen::features) struct BlockEntry {
    properties: Vec<(String, Vec<String>)>,
    ids: Vec<u32>,
    default: u32,
    /// The ID and the property values of each state.
    states: Vec<(u32, Vec<u8>)>,
}

impl BlockEntry {
    /// The block `name` at `index`, and records the block and property values of its states.
    pub(super) fn record(
        self,
        name: String,
        index: u32,
        states: &mut [(u32, Vec<u8>)],
    ) -> BlockInfo {
        for (id, values) in self.states {
            if let Some(slot) = states.get_mut(id as usize) {
                *slot = (index, values);
            }
        }
        BlockInfo {
            name,
            properties: self.properties,
            ids: self.ids,
            default: self.default,
        }
    }
}

impl TryFrom<Value> for BlockEntry {
    type Error = DataError;

    fn try_from(entry: Value) -> Result<Self, DataError> {
        read(&entry)
    }
}

fn read(entry: &Value) -> Result<BlockEntry, DataError> {
    let properties: Vec<(String, Vec<String>)> = entry["properties"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, v)| {
            let values = v.as_array().into_iter().flatten();
            (
                k.clone(),
                values
                    .filter_map(|s| s.as_str().map(str::to_owned))
                    .collect(),
            )
        })
        .collect();
    let total: usize = properties.iter().map(|p| p.1.len()).product();
    let mut ids = vec![0; total.max(1)];
    let mut default = 0;
    let mut states = Vec::new();
    for state in entry["states"].as_array().into_iter().flatten() {
        let id = u32::try_from(state["id"].as_u64().unwrap_or(0))
            .map_err(|_| DataError::invalid("state id"))?;
        let mut values = Vec::new();
        let mut radix = 0;
        for (key, all) in &properties {
            let v = state["properties"][key].as_str().unwrap_or_default();
            let at = all.iter().position(|x| x == v).unwrap_or(0);
            radix = radix * all.len() + at;
            values.push(java::low_byte(at));
        }
        ids[radix] = id;
        if state["default"].as_bool().unwrap_or(false) {
            default = id;
        }
        states.push((id, values));
    }
    Ok(BlockEntry {
        properties,
        ids,
        default,
        states,
    })
}
