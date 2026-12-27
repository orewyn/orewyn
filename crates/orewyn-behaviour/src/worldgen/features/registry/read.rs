//! Reading one block of `blocks.json`.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::BlockInfo;
use crate::vanilla::worldgen::data::DataError;

/// Reads one block of `blocks.json`, and records the block and property values of its states.
pub(super) fn read_block(
    name: &str,
    entry: &Value,
    index: u32,
    states: &mut [(u32, Vec<u8>)],
) -> Result<BlockInfo, DataError> {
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
        if let Some(slot) = states.get_mut(id as usize) {
            *slot = (index, values);
        }
    }
    Ok(BlockInfo {
        name: name.to_owned(),
        properties,
        ids,
        default,
    })
}
