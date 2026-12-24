//! Every recipe of the data is built, or its type is listed with the milestone that builds it.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use super::{VERSION_NAME, json, load};

#[test]
fn every_recipe_type_is_built_or_listed() {
    let data = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla"));
    let version = data.join(VERSION_NAME);
    let registries = json(&version.join("reports/registries.json")).unwrap();
    let ids: BTreeMap<String, i32> = registries["minecraft:item"]["entries"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, e)| {
            let id = e["protocol_id"].as_i64().unwrap();
            (name.clone(), i32::try_from(id).unwrap())
        })
        .collect();
    // Loading fails on a type that is neither built nor listed.
    let recipes = load(data, &ids).unwrap().recipes.clone();
    assert!(recipes.smithing.len() > 1);
    let count = |kind: &str| {
        let dir = version.join("data/minecraft/recipe");
        let files = std::fs::read_dir(dir).unwrap();
        let files = files.map(|f| f.unwrap().path()).filter(|p| p.is_file());
        let typed = |path: std::path::PathBuf| {
            json(&path).unwrap().get("type").and_then(Value::as_str) == Some(kind)
        };
        files.filter(|p| typed(p.clone())).count()
    };
    assert_eq!(recipes.cutting.len(), count("minecraft:stonecutting"));
    assert_eq!(recipes.shaped.len(), count("minecraft:crafting_shaped"));
    assert!(recipes.special.len() >= count("minecraft:crafting_transmute"));
}
