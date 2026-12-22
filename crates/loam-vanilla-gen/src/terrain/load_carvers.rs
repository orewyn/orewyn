//! The carvers of every biome, read once for a generator.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::carver::Carver;
use crate::data::{DataError, WorldgenData};

pub(super) type Carvers = (BTreeMap<String, Carver>, BTreeMap<String, Vec<String>>);

/// The carvers of every biome in the parameter report, read once.
pub(super) fn load_carvers(data: &WorldgenData, report: &Value) -> Result<Carvers, DataError> {
    let mut carvers = BTreeMap::new();
    let mut by_biome = BTreeMap::new();
    let entries = report["biomes"].as_array().map_or(&[][..], Vec::as_slice);
    for entry in entries {
        let biome = entry["biome"].as_str().unwrap_or_default();
        if by_biome.contains_key(biome) {
            continue;
        }
        let ids: Vec<String> = data.read("biome", biome)?["carvers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect();
        for id in &ids {
            if !carvers.contains_key(id) {
                carvers.insert(id.clone(), Carver::load(data, id)?);
            }
        }
        by_biome.insert(biome.to_owned(), ids);
    }
    Ok((carvers, by_biome))
}
