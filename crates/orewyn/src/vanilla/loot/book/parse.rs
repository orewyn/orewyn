//! The JSON of an edit.

use orewyn_shared::world::loot::Refused;
use serde_json::Value;

use super::MAX_JSON;

pub(super) fn parse(json: &str) -> Result<Value, Refused> {
    if json.len() > MAX_JSON {
        return Err(format!("the JSON is over {MAX_JSON} bytes"));
    }
    serde_json::from_str(json).map_err(|e| e.to_string())
}
