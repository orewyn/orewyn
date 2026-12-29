//! A biome as the client reads it. The keys that a server alone reads, such as `features`,
//! are taken and not sent.

use serde_json::{Map, Value};

use super::attributes::{ATTRIBUTES, synced};
use super::shared::{BOOL, NUMBER, RGB};
use crate::form::{Field, Form, opt, req};

static EFFECTS: [Field; 5] = [
    req("water_color", &RGB),
    opt("foliage_color", &RGB),
    opt("dry_foliage_color", &RGB),
    opt("grass_color", &RGB),
    opt(
        "grass_color_modifier",
        &Form::Word(&["none", "dark_forest", "swamp"]),
    ),
];

/// A key that is not sent, so it may hold anything.
const UNSENT: Form = Form::Anything;

pub(super) static BIOME: [Field; 10] = [
    req("has_precipitation", &BOOL),
    req("temperature", &NUMBER),
    opt("temperature_modifier", &Form::Word(&["none", "frozen"])),
    req("downfall", &NUMBER),
    opt("attributes", &ATTRIBUTES),
    req("effects", &Form::Object(&EFFECTS)),
    opt("carvers", &UNSENT),
    opt("features", &UNSENT),
    opt("spawners", &UNSENT),
    opt("spawn_costs", &UNSENT),
];

const SENT: [&str; 6] = [
    "has_precipitation",
    "temperature",
    "temperature_modifier",
    "downfall",
    "attributes",
    "effects",
];

/// The part of a biome that the client is sent.
pub(crate) fn sent(biome: &Value) -> Value {
    let Some(map) = biome.as_object() else {
        return Value::Null;
    };
    let kept = map.iter().filter(|(k, _)| SENT.contains(&k.as_str()));
    let mut out: Map<String, Value> = kept.map(|(k, v)| (k.clone(), v.clone())).collect();
    if let Some(attributes) = out.get("attributes").and_then(Value::as_object) {
        let synced = attributes.iter().filter(|(k, _)| synced(k));
        let synced: Map<String, Value> = synced.map(|(k, v)| (k.clone(), v.clone())).collect();
        out.insert("attributes".into(), Value::Object(synced));
    }
    Value::Object(out)
}
