//! What the drops of vanilla tables do with the world around them.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails with a message"
)]

use crate::vanilla::loot::common;

use std::sync::Arc;

use orewyn::vanilla::loot::{BlockState, Components, ItemStack, LootContext, LootWorld, id};
use orewyn::vanilla::worldgen::random::LegacyRandom;
use serde_json::json;

use common::{count, totals};

struct Meadow {
    map: bool,
}

impl LootWorld for Meadow {
    fn biome(&self, _: [i32; 3]) -> Option<&str> {
        Some("minecraft:plains")
    }

    fn block(&self, offset: [i32; 3]) -> Option<BlockState<'_>> {
        (offset == [0, 1, 0]).then_some(BlockState {
            block: "minecraft:tall_grass",
            properties: &[("half", "upper")],
        })
    }

    fn exploration_map(&self, _: &str, _: &str, _: i32, _: bool) -> Option<Components> {
        let components = Components::from([(id("map_id"), Arc::new(json!(7)))]);
        self.map.then_some(components)
    }
}

#[test]
fn location_checks_ask_the_world() {
    let Some(tables) = common::tables() else {
        return;
    };
    let lower = LootContext {
        block_state: Some(BlockState {
            block: "minecraft:tall_grass",
            properties: &[("half", "lower")],
        }),
        ..LootContext::default()
    };
    let shears = ItemStack::new(id("shears"), 1);
    let cut = |world| LootContext {
        tool: Some(&shears),
        world,
        ..lower
    };
    let meadow = Meadow { map: false };
    let table = "minecraft:blocks/tall_grass";
    let drops = totals(tables, table, &cut(Some(&meadow)), 1);
    assert_eq!(count(&drops, "short_grass"), 2);
    assert!(totals(tables, table, &cut(None), 1).is_empty());
}

#[test]
fn a_map_without_a_structure_is_dropped() {
    let Some(tables) = common::tables() else {
        return;
    };
    let table = "minecraft:chests/shipwreck_map";
    let with = |map| {
        let meadow = Meadow { map };
        let context = LootContext {
            world: Some(&meadow),
            ..LootContext::default()
        };
        count(&totals(tables, table, &context, 5), "buried_treasure_map")
    };
    assert_eq!(with(true), 5);
    assert_eq!(with(false), 0);
}

#[test]
fn block_entity_data_and_dynamic_drops_reach_the_stacks() {
    let Some(tables) = common::tables() else {
        return;
    };
    let name = Arc::new(json!("Box"));
    let data = Components::from([
        (id("custom_name"), Arc::clone(&name)),
        (id("damage"), Arc::new(json!(3))),
    ]);
    let context = LootContext {
        block_entity: Some(&data),
        ..LootContext::default()
    };
    let table = tables.get("minecraft:blocks/shulker_box").expect("table");
    let mut out = Vec::new();
    let mut roller = tables.roller();
    roller.roll(table, &context, &mut LegacyRandom::new(1), &mut out);
    let components = &out.first().expect("the box").components;
    assert_eq!(components.get("minecraft:custom_name"), Some(&name));
    assert_eq!(components.get("minecraft:damage"), None, "not included");

    let sherds = [ItemStack::new(id("angler_pottery_sherd"), 1)];
    let dynamic = [("minecraft:sherds", &sherds[..])];
    let context = LootContext {
        block_state: Some(BlockState {
            block: "minecraft:decorated_pot",
            properties: &[("cracked", "true")],
        }),
        dynamic_drops: &dynamic,
        ..LootContext::default()
    };
    let drops = totals(tables, "minecraft:blocks/decorated_pot", &context, 1);
    assert_eq!(count(&drops, "angler_pottery_sherd"), 1);
}
