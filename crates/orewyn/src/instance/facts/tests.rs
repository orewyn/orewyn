//! The answers for every block state and item, against the vanilla reports.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context as _;
use serde_json::Value;

use super::facts;
use crate::edge::VERSION_NAME;

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla")
}

fn report(name: &str) -> anyhow::Result<Value> {
    let path = data_dir().join(VERSION_NAME).join("reports").join(name);
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("{}: run `cargo xtask extract-data`", path.display()))?;
    Ok(serde_json::from_str(&text)?)
}

fn lines(text: &str) -> BTreeMap<&str, &str> {
    text.lines().filter_map(|l| l.split_once('=')).collect()
}

fn vanilla() -> anyhow::Result<Arc<dyn orewyn_shared::world::facts::Facts>> {
    let ids = crate::instance::vanilla::items(&data_dir())?;
    let items = crate::instance::item_data::load(&data_dir(), &ids)?;
    Ok(facts(&data_dir(), &items))
}

#[test]
fn every_block_state_matches_the_reports() -> anyhow::Result<()> {
    let facts = vanilla()?;
    let behaviour = report("behaviour.json")?;
    let light = report("light.json")?;
    let blocks = report("blocks.json")?;
    let mut checked = 0;
    for (name, block) in blocks.as_object().context("no blocks")? {
        for state in block["states"].as_array().context("no states")? {
            let id = u32::try_from(state["id"].as_u64().context("no id")?)?;
            let at = id as usize;
            let answer = facts.block(id).map_err(anyhow::Error::msg)?;
            let answer = lines(&answer);
            let row = &behaviour["states"][at];
            #[allow(
                clippy::cast_possible_truncation,
                reason = "vanilla's hardness is a float"
            )]
            let hardness = row[0].as_f64().context("no hardness")? as f32;
            assert_eq!(answer["hardness"], hardness.to_string(), "{name} {id}");
            assert_eq!(
                answer["requires-tool"],
                (row[1] == 1).to_string(),
                "{name} {id}"
            );
            // The light report has a row of emission, dampening and more for each state.
            let row = &light["states"][at];
            assert_eq!(answer["light-emission"], row[0].to_string(), "{name} {id}");
            assert_eq!(answer["light-opacity"], row[1].to_string(), "{name} {id}");
            for (property, value) in state["properties"].as_object().into_iter().flatten() {
                let value = value.as_str().context("a value is no string")?;
                let same = facts.with_property(id, property, value);
                assert_eq!(same, Ok(id), "{name} {property}={value}");
            }
            checked += 1;
        }
    }
    assert!(checked > 25_000, "only {checked} states");
    Ok(())
}

#[test]
fn every_item_matches_the_reports() -> anyhow::Result<()> {
    let facts = vanilla()?;
    let ids = crate::instance::vanilla::items(&data_dir())?;
    for name in ids.keys() {
        let short = name.trim_start_matches("minecraft:");
        let report = report(&format!("items/{short}.json"))?;
        let c = &report["components"];
        let answer = facts.item(name).map_err(anyhow::Error::msg)?;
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
    Ok(())
}

#[test]
fn tags_tools_and_property_changes() -> anyhow::Result<()> {
    let facts = vanilla()?;
    let state = |name: &str, properties: &[(&str, &str)]| {
        let blocks = crate::instance::vanilla::read_blocks(&data_dir())?;
        blocks.state_id(name, properties).context("no such state")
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

    let stone = state("minecraft:stone", &[])?;
    assert_eq!(facts.correct_tool("", stone), Ok(false));
    assert_eq!(facts.correct_tool("wooden_pickaxe", stone), Ok(true));
    assert_eq!(facts.correct_tool("wooden_shovel", stone), Ok(false));
    assert_eq!(
        facts.correct_tool("", state("minecraft:dirt", &[])?),
        Ok(true)
    );

    let x = state("minecraft:oak_log", &[("axis", "x")])?;
    let z = state("minecraft:oak_log", &[("axis", "z")])?;
    assert_eq!(facts.with_property(x, "axis", "z"), Ok(z));
    assert!(facts.with_property(x, "facing", "north").is_err());
    assert!(facts.with_property(x, "axis", "north").is_err());
    assert!(facts.with_property(u32::MAX, "axis", "z").is_err());
    Ok(())
}
