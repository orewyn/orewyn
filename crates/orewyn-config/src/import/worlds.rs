//! `level-name` and the properties of the world: one table for each of the
//! three dimensions of the save.

use std::path::Path;

use toml::{Table, Value};

use super::Draft;
use crate::config::{DIMENSION_TYPES, FALLOW_GENERATOR, FALLOW_MOBS, PRESETS};

/// The ID of each dimension, in the order of [`DIMENSION_TYPES`].
const DIMENSIONS: [&str; 3] = [
    "orewyn:world",
    "orewyn:world_nether",
    "orewyn:world_the_end",
];

/// The properties of the world, which only an import reads.
const WORLD: [&str; 7] = [
    "difficulty",
    "generate-structures",
    "generator-settings",
    "hardcore",
    "level-name",
    "level-seed",
    "level-type",
];

/// Names each property of the world that a start leaves out.
pub(super) fn skip(draft: &mut Draft) {
    for name in WORLD {
        if draft.take(name).is_some() {
            let why = "a start takes no world from the file; run `orewyn import` or write a \
                       world table";
            draft.note(name, why);
        }
    }
}

/// Writes the three worlds, which share the save of the vanilla server.
pub(super) fn apply(draft: &mut Draft, server: &Path) {
    let level = draft
        .take("level-name")
        .unwrap_or_else(|| "world".to_owned());
    let path = server.join(level).display().to_string();
    let mut shared = Table::new();
    for (key, value) in [
        ("storage", "vanilla:anvil"),
        ("lighting", "vanilla:lighting"),
        ("physics", "vanilla:physics"),
        ("path", path.as_str()),
    ] {
        shared.insert(key.to_owned(), value.into());
    }
    if let Some(seed) = draft.take("level-seed") {
        shared.insert("seed".to_owned(), seed.into());
    }
    if let Some(difficulty) = draft.take("difficulty") {
        shared.insert("difficulty".to_owned(), difficulty.into());
    }
    for (name, key) in [
        ("hardcore", "hardcore"),
        ("generate-structures", "structures"),
    ] {
        if let Some(flag) = draft.flag(name) {
            shared.insert(key.to_owned(), flag.into());
        }
    }
    draft.set("level-name", &["worlds", "default"], DIMENSIONS[0]);
    for (id, dimension) in DIMENSIONS.into_iter().zip(DIMENSION_TYPES) {
        let mut table = shared.clone();
        table.insert("type".to_owned(), dimension.into());
        table.insert("generator".to_owned(), FALLOW_GENERATOR.into());
        table.insert("mobs".to_owned(), FALLOW_MOBS.into());
        draft.set("level-name", &["worlds", id], table);
    }
    preset(draft);
}

/// `level-type` and `generator-settings`, which only the overworld has.
fn preset(draft: &mut Draft) {
    let settings = draft.take("generator-settings").filter(|s| s != "{}");
    let level_type = draft.take("level-type");
    let name = level_type
        .as_deref()
        .map_or("normal", |t| t.strip_prefix("minecraft:").unwrap_or(t));
    if !PRESETS.contains(&name) {
        let why = "Orewyn does not make this world type; the overworld is `normal`";
        draft.note("level-type", why);
    } else if name != "normal" {
        draft.set("level-type", &["worlds", DIMENSIONS[0], "preset"], name);
    }
    let Some(settings) = settings else { return };
    match (name, flat(&settings)) {
        ("flat", Some(table)) => {
            let key = ["worlds", DIMENSIONS[0], "flat"];
            draft.set("generator-settings", &key, table);
        }
        _ => draft.note(
            "generator-settings",
            "only the layers, biome, features, lakes and structure sets of a flat world \
             are read; set `flat` or `biome` of the world",
        ),
    }
}

/// The JSON of a flat world as a `flat` table; `None` when it says more than
/// that table can, or is not such JSON.
// ponytail: a flat world with its own biome keeps the default biome only when
// it is plains. Upgrade path: set the `biome` key from the JSON.
fn flat(json: &str) -> Option<Table> {
    let serde_json::Value::Object(fields) = serde_json::from_str(json).ok()? else {
        return None;
    };
    let mut table = Table::new();
    for (key, value) in fields {
        match key.as_str() {
            "layers" => {
                let layers = value.as_array()?.iter().map(|l| {
                    let block = l.get("block")?.as_str()?;
                    let height = l.get("height")?.as_u64()?;
                    Some(Value::from(format!("{height}*{block}")))
                });
                table.insert(
                    "layers".to_owned(),
                    layers.collect::<Option<Vec<_>>>()?.into(),
                );
            }
            "features" | "lakes" => {
                table.insert(key, value.as_bool()?.into());
            }
            "structure_overrides" => {
                let sets: Option<Vec<_>> = match &value {
                    serde_json::Value::String(one) => Some(vec![Value::from(one.as_str())]),
                    other => other
                        .as_array()?
                        .iter()
                        .map(|s| s.as_str().map(Value::from))
                        .collect(),
                };
                table.insert("structure-sets".to_owned(), sets?.into());
            }
            "biome" if value == "minecraft:plains" => {}
            _ => return None,
        }
    }
    Some(table)
}
