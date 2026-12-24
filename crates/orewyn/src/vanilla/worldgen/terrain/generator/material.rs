//! The material rule of a dimension.

use serde_json::Value;

use crate::vanilla::worldgen::data::{DataError, WorldgenData};
use crate::vanilla::worldgen::state::RandomState;
use crate::vanilla::worldgen::terrain::material::{Loader, MaterialRule, OreVeinRule};

/// Reads the dimension's material rule; `ore_vein` comes through the loader's hook.
pub(super) fn load_material_rule(
    data: &WorldgenData,
    state: &RandomState,
    json: &Value,
) -> Result<Box<dyn MaterialRule>, DataError> {
    let hook = |ty: &str, json: &Value| -> Result<Option<Box<dyn MaterialRule>>, DataError> {
        if ty != "ore_vein" {
            return Ok(None);
        }
        Ok(Some(Box::new(OreVeinRule::from_json(state, json)?)))
    };
    Loader::new(data, state, &hook).rule(json)
}
