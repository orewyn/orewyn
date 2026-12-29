//! The answers for every block state and item, against the vanilla reports.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;

use super::facts;
use crate::version::VERSION_NAME;

fn content() -> Arc<orewyn_datapack::Content> {
    let version = data_dir().join(VERSION_NAME);
    Arc::new(orewyn_datapack::Content::vanilla(&version).unwrap())
}

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla")
}

fn report(name: &str) -> Value {
    let path = data_dir().join(VERSION_NAME).join("reports").join(name);
    let text = std::fs::read_to_string(&path).expect("run `cargo xtask extract-data`");
    serde_json::from_str(&text).unwrap()
}

fn lines(text: &str) -> BTreeMap<&str, &str> {
    text.lines().filter_map(|l| l.split_once('=')).collect()
}

fn vanilla() -> Arc<dyn orewyn_shared::world::facts::Facts> {
    let ids = crate::instance::vanilla::items(&data_dir()).unwrap();
    let items = crate::instance::item_data::load_vanilla(&data_dir(), &ids).unwrap();
    let sync = crate::instance::vanilla::load(&data_dir(), &blocks_of(&data_dir())).unwrap();
    facts(&data_dir(), &items, &sync, &content())
}

#[test]
fn every_block_state_matches_the_reports() {
    let facts = vanilla();
    let behaviour = report("behaviour.json");
    let light = report("light.json");
    let blocks = report("blocks.json");
    let mut checked = 0;
    for (name, block) in blocks.as_object().unwrap() {
        for state in block["states"].as_array().unwrap() {
            let id = u32::try_from(state["id"].as_u64().unwrap()).unwrap();
            let at = id as usize;
            let answer = facts.block(id).unwrap();
            let answer = lines(&answer);
            let row = &behaviour["states"][at];
            #[allow(
                clippy::cast_possible_truncation,
                reason = "vanilla's hardness is a float"
            )]
            let hardness = row[0].as_f64().unwrap() as f32;
            assert_eq!(answer["hardness"], hardness.to_string(), "{name} {id}");
            assert_eq!(
                answer["requires-tool"],
                (row[1] == 1).to_string(),
                "{name} {id}"
            );
            assert_eq!(answer["map-color"], row[9].to_string(), "{name} {id}");
            assert_eq!(
                answer["fluid-map-color"],
                row[10].to_string(),
                "{name} {id}"
            );
            // The light report has a row of emission, dampening and more for each state.
            let row = &light["states"][at];
            assert_eq!(answer["light-emission"], row[0].to_string(), "{name} {id}");
            assert_eq!(answer["light-opacity"], row[1].to_string(), "{name} {id}");
            for (property, value) in state["properties"].as_object().into_iter().flatten() {
                let value = value.as_str().unwrap();
                let same = facts.with_property(id, property, value);
                assert_eq!(same, Ok(id), "{name} {property}={value}");
            }
            checked += 1;
        }
    }
    assert!(checked > 25_000, "only {checked} states");
}

#[test]
fn every_item_matches_the_reports() {
    let facts = vanilla();
    let ids = crate::instance::vanilla::items(&data_dir()).unwrap();
    for name in ids.keys() {
        let short = name.trim_start_matches("minecraft:");
        let report = report(&format!("items/{short}.json"));
        let c = &report["components"];
        let answer = facts.item(name).unwrap();
        let answer = lines(&answer);
        let max_stack = c["minecraft:max_stack_size"].as_u64().unwrap_or(1);
        assert_eq!(answer["max-stack"], max_stack.to_string(), "{name}");
        let max_damage = c["minecraft:max_damage"].as_u64().unwrap_or(0);
        assert_eq!(answer["max-damage"], max_damage.to_string(), "{name}");
        let food = c.get("minecraft:food");
        assert_eq!(
            answer.contains_key("food-nutrition"),
            food.is_some(),
            "{name}"
        );
        if let Some(food) = food {
            assert_eq!(
                answer["food-nutrition"],
                food["nutrition"].to_string(),
                "{name}"
            );
        }
    }
}

#[test]
fn tags_tools_and_property_changes() {
    let facts = vanilla();
    let state = |name: &str, properties: &[(&str, &str)]| {
        let blocks = crate::instance::vanilla::read_blocks(&data_dir()).unwrap();
        blocks.state_id(name, properties).expect("such a state")
    };
    assert_eq!(facts.tagged("block", "logs", "oak_log[axis=y]"), Ok(true));
    assert_eq!(
        facts.tagged("item", "minecraft:beds", "minecraft:stone"),
        Ok(false)
    );
    assert!(
        facts
            .tag("block", "minecraft:logs")
            .is_ok_and(|m| m.lines().any(|l| l == "minecraft:oak_log"))
    );
    assert!(facts.tag("block", "no_such_tag").is_err());
    assert!(facts.tag("biome", "logs").is_err());
    assert!(facts.tagged("item", "beds", "no_such_item").is_err());
    for (registry, tag, member) in [
        ("fluid", "water", "water"),
        ("biome", "is_forest", "minecraft:forest"),
        ("enchantment", "exclusive_set/damage", "sharpness"),
        ("entity_type", "skeletons", "stray"),
    ] {
        assert_eq!(
            facts.tagged(registry, tag, member),
            Ok(true),
            "{registry} {tag}"
        );
        assert!(facts.tagged(registry, tag, "no_such_entry").is_err());
    }
    let banned = facts.tag("sound_event", "logs").unwrap_err();
    assert!(banned.contains("`entity_type`"), "{banned}");

    let stone = state("minecraft:stone", &[]);
    assert_eq!(facts.correct_tool("", stone), Ok(false));
    assert_eq!(facts.correct_tool("wooden_pickaxe", stone), Ok(true));
    assert_eq!(facts.correct_tool("wooden_shovel", stone), Ok(false));
    assert_eq!(
        facts.correct_tool("", state("minecraft:dirt", &[])),
        Ok(true)
    );

    let x = state("minecraft:oak_log", &[("axis", "x")]);
    let z = state("minecraft:oak_log", &[("axis", "z")]);
    assert_eq!(facts.with_property(x, "axis", "z"), Ok(z));
    assert!(facts.with_property(x, "facing", "north").is_err());
    assert!(facts.with_property(x, "axis", "north").is_err());
    assert!(facts.with_property(u32::MAX, "axis", "z").is_err());
}

#[test]
fn every_biome_has_its_id_name_and_climate() {
    let facts = vanilla();
    let sync = crate::instance::vanilla::load(&data_dir(), &blocks_of(&data_dir())).unwrap();
    let biomes = crate::instance::world_providers::biome_registry(&sync);
    assert!(!biomes.is_empty());
    for id in 0..u32::try_from(biomes.len()).unwrap() {
        let name = facts.biome_name(id).unwrap();
        assert_eq!(facts.biome_id(&name), Ok(id));
        let file = name.strip_prefix("minecraft:").unwrap();
        let path = data_dir()
            .join(VERSION_NAME)
            .join(format!("data/minecraft/worldgen/biome/{file}.json"));
        let doc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let answer = facts.biome_climate(id).unwrap();
        let answer = lines(&answer);
        #[allow(
            clippy::cast_possible_truncation,
            reason = "vanilla's temperature is a float"
        )]
        let temperature = doc["temperature"].as_f64().unwrap() as f32;
        assert_eq!(answer["temperature"].parse(), Ok(temperature), "{name}");
        let frozen = doc["temperature_modifier"] == "frozen";
        assert_eq!(answer["frozen"].parse(), Ok(frozen), "{name}");
        let falls = doc["has_precipitation"] == true;
        assert_eq!(answer["precipitation"].parse(), Ok(falls), "{name}");
        let humid = doc["attributes"]["minecraft:gameplay/increased_fire_burnout"] == true;
        assert_eq!(
            answer["increased-fire-burnout"].parse(),
            Ok(humid),
            "{name}"
        );
    }
    assert_eq!(facts.biome_id("plains"), facts.biome_id("minecraft:plains"));
    assert!(facts.biome_id("minecraft:nowhere").is_err());
    assert!(facts.biome_name(u32::MAX).is_err());
    assert!(facts.biome_climate(u32::MAX).is_err());
}

/// A predicate compares the stored form of a component: every default must have one.
#[cfg(feature = "java")]
#[test]
fn every_default_component_has_a_stored_form() {
    use crate::model::item::{ComponentRefusal, ComponentRules};

    let data = data_dir();
    let sync = crate::instance::vanilla::load(&data, &blocks_of(&data)).unwrap();
    let rules = crate::edge::ComponentCodec::new(&sync);
    let ids = crate::instance::vanilla::items(&data).unwrap();
    let read = crate::instance::item_data::load_vanilla(&data, &ids).unwrap();
    let format = read.format.as_ref().unwrap();
    let items = data.join(VERSION_NAME).join("reports/items");
    let mut refused = BTreeMap::new();
    for file in std::fs::read_dir(items).unwrap() {
        let path = file.unwrap().path();
        let item: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let written = format.json_components(&item["components"].to_string());
        for (name, value) in written.unwrap().iter() {
            if rules.read(name, value) == Err(ComponentRefusal::Malformed) {
                refused.insert(name.to_owned(), path.clone());
            }
        }
    }
    assert!(refused.is_empty(), "{refused:#?}");
}

fn blocks_of(data: &std::path::Path) -> orewyn_shared::world::BlockRegistry {
    crate::instance::vanilla::read_blocks(data).unwrap()
}
