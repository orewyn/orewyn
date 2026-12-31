//! Every recipe of the data is built, or its type is listed with the milestone that builds it.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::Path;
use std::sync::Arc;

use serde_json::Value;

use super::{VERSION_NAME, build, files, json, load_vanilla, vanilla_content};
use crate::instance::vanilla::items;
use crate::model::item::{ItemData, ItemFiles, ItemStack, Merchant};
use crate::vanilla::reports::PickTable;

/// Where `cargo xtask extract-data` writes.
pub(super) fn data() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla"))
}

/// The items and recipes of vanilla.
pub(super) fn vanilla() -> Arc<ItemData> {
    load_vanilla(data(), &items(data()).unwrap()).unwrap()
}

#[test]
fn every_recipe_type_is_built_or_listed() {
    let version = data().join(VERSION_NAME);
    // Loading fails on a type that is neither built nor listed.
    let recipes = vanilla().recipes.clone();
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

#[test]
fn every_brewing_recipe_mixes() {
    let version = data().join(VERSION_NAME);
    let items = vanilla();
    let format = items.format.clone().unwrap();
    let potion = |stack: &ItemStack| format.potion(&stack.components).potion;
    let stack = |side: &Value| {
        let name = side["item"].as_str().unwrap();
        let components = side["potion_contents"]["potions"].as_str().map_or_else(
            Value::default,
            |p| serde_json::json!({"minecraft:potion_contents": {"potion": p}}),
        );
        let components = if components.is_null() {
            "{}".to_owned()
        } else {
            components.to_string()
        };
        format
            .loot_stack(&items.table, name, 1, &components)
            .unwrap()
    };
    let dir = version.join("data/minecraft/recipe/brewing");
    let mut tried = 0;
    for file in std::fs::read_dir(dir).unwrap() {
        let recipe = json(&file.unwrap().path()).unwrap();
        let (input, reagent) = (stack(&recipe["input"]), stack(&recipe["reagent"]));
        let made = items.recipes.brewing.mix(&input, &reagent, potion);
        let want = recipe["output"]["components"]["minecraft:potion_contents"]["potion"].as_str();
        let got = made.map(|m| (m.kind.name.clone(), potion(m)));
        let id = recipe["output"]["id"].as_str().unwrap().to_owned();
        assert_eq!(got, Some((id, want.map(str::to_owned))), "{recipe}");
        tried += 1;
    }
    assert!(tried > 200, "{tried}");
}

#[test]
fn a_trade_for_several_villager_types_is_offered_by_each() {
    let trades = vanilla().trades.clone();
    // A fisherman of level 5 buys the boat of its village, which two types share.
    let boats = |villager_type: &str| {
        let fisherman = Merchant {
            profession: "minecraft:fisherman".to_owned(),
            villager_type: villager_type.to_owned(),
            level: 5,
            xp: 0,
            offers: None,
        };
        let drawn = trades.draw(&fisherman, |_| 0);
        drawn
            .iter()
            .filter(|o| o.cost.kind.name.ends_with("_boat"))
            .count()
    };
    for villager_type in ["desert", "jungle", "snow", "taiga", "plains"] {
        assert_eq!(
            boats(&format!("minecraft:{villager_type}")),
            1,
            "{villager_type}"
        );
    }
}

#[test]
fn the_tables_of_the_prepared_file_equal_those_of_the_json_files() {
    let version = data().join(VERSION_NAME);
    let ids = items(data()).unwrap();
    let read = files::read(&version, &ids).unwrap();
    let kept: ItemFiles = postcard::from_bytes(&postcard::to_allocvec(&read).unwrap()).unwrap();
    assert_eq!(kept, read);
    let content = Arc::new(vanilla_content(data()).unwrap());
    let report = std::fs::read_to_string(version.join("reports/behaviour.json")).unwrap();
    let picks = PickTable::from_report(&report).unwrap().rows;
    let made = build(read, picks.clone(), &content).unwrap();
    let again = build(kept, picks, &content).unwrap();
    for id in ids.values() {
        assert_eq!(made.table.by_id(*id), again.table.by_id(*id));
    }
    assert_eq!(format!("{:?}", made.trades), format!("{:?}", again.trades));
    let paintings = |items: &ItemData| format!("{:?}", items.paintings);
    assert_eq!(paintings(&made), paintings(&again));
    assert_eq!(made.instruments, again.instruments);
    assert_eq!(made.recipes.shaped.len(), again.recipes.shaped.len());
    assert!(!made.trades.0.is_empty() && !made.paintings.is_empty());
}
