#![allow(dead_code, reason = "test helpers, not all used by each test")]

use std::path::{Path, PathBuf};

use orewyn_behaviour::progress::{Catalogue, Id, Tags, Timestamp};
use serde_json::{Value, json};

pub fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1")
}

pub fn registries() -> Option<Value> {
    if !data().join("version.json").exists() {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return None;
    }
    let text = std::fs::read(data().join("reports/registries.json")).unwrap();
    Some(serde_json::from_slice(&text).unwrap())
}

/// A criterion that having `item` in the inventory grants.
fn has(item: &str) -> Value {
    json!({
        "trigger": "minecraft:inventory_changed",
        "conditions": {"items": [{"items": item}]},
    })
}

/// A chain of five shown advancements, each earned by its item, a hidden one that a tick
/// earns, and one with a criterion for each of two biomes.
pub fn tree() -> Catalogue {
    let shown = |parent: Option<&str>, item: &str| {
        let mut file = json!({
            "display": {
                "icon": {"id": "minecraft:stone"},
                "title": item,
                "description": item,
            },
            "criteria": {item: has(item)},
        });
        if let Some(parent) = parent {
            file["parent"] = parent.into();
        }
        file
    };
    let biome = json!({"trigger": "minecraft:location"});
    let files = [
        ("story/root", shown(None, "crafting_table")),
        ("story/mine_stone", shown(Some("story/root"), "cobblestone")),
        (
            "story/upgrade_tools",
            shown(Some("story/mine_stone"), "stone_pickaxe"),
        ),
        (
            "story/smelt_iron",
            shown(Some("story/upgrade_tools"), "iron_ingot"),
        ),
        (
            "story/iron_tools",
            shown(Some("story/smelt_iron"), "iron_pickaxe"),
        ),
        (
            "recipes/table",
            json!({
                "criteria": {"tick": {"trigger": "minecraft:tick"}},
                "rewards": {"recipes": ["crafting_table"]},
            }),
        ),
        (
            "story/enter_the_nether",
            json!({"criteria": {"entered": {
                "trigger": "minecraft:changed_dimension",
                "conditions": {"to": "minecraft:the_nether"},
            }}}),
        ),
        (
            "adventure/adventuring_time",
            json!({"criteria": {"minecraft:plains": biome, "minecraft:forest": biome}}),
        ),
    ];
    let files = files.into_iter().map(|(name, file)| (id(name), file));
    Catalogue::from_json(files, &Tags::default()).unwrap()
}

pub fn id(text: &str) -> Id {
    Id::parse(text).unwrap()
}

pub fn at(seconds: i64) -> Timestamp {
    Timestamp::utc(1_700_000_000 + seconds)
}
