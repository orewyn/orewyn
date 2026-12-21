//! `OreVeinRule` read from a `material_rule` JSON file.

use serde_json::Value;

use super::OreVeinRule;
use crate::data::DataError;
use crate::density::compile;
use crate::state::RandomState;
use crate::terrain::Block;
use crate::volume::Volume;

/// A block state JSON: a name, or an object with `Name` and `Properties`.
fn block_state(v: &Value) -> Option<Block> {
    if let Some(name) = v.as_str() {
        return Some(Block::new(name));
    }
    let name = v.get("Name")?.as_str()?;
    let props = v.get("Properties").and_then(Value::as_object);
    match props {
        Some(p) if !p.is_empty() => {
            let list: Vec<String> = p
                .iter()
                .map(|(k, v)| format!("{k}={}", v.as_str().unwrap_or("")))
                .collect();
            Some(Block::new(&format!("{name}[{}]", list.join(","))))
        }
        _ => Some(Block::new(name)),
    }
}

impl OreVeinRule {
    /// Reads an `ore_vein` rule. `volume` is the chunk's volume.
    ///
    /// # Errors
    /// When a field is missing or a density function cannot be compiled.
    pub fn from_json(state: &RandomState, json: &Value, volume: Volume) -> Result<Self, DataError> {
        let bad = |key: &str| DataError::invalid(format!("ore_vein: bad `{key}`"));
        let block = |key: &str| json.get(key).and_then(block_state).ok_or_else(|| bad(key));
        let function = |key: &str| compile(state, json.get(key).ok_or_else(|| bad(key))?);
        let chance = json
            .get("raw_ore_chance")
            .and_then(Value::as_f64)
            .ok_or_else(|| bad("raw_ore_chance"))?;
        Ok(Self {
            ore_block: block("ore_block")?,
            raw_ore_block: block("raw_ore_block")?,
            filler_block: block("filler_block")?,
            raw_ore_chance: chance as f32,
            density: function("density")?,
            richness: function("richness")?,
            filler_gap: function("filler_gap")?,
            random: state.random_factory("minecraft:ore"),
            volume,
        })
    }
}
