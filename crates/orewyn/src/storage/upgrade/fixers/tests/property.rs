//! Upgrading in two parts gives what upgrading at once gives.

use crate::protocol::NbtCompound;
use orewyn_shared::world::provider::{UPGRADE_CHUNK, UPGRADE_LEVEL};
use proptest::prelude::*;
use serde_json::{Value, json};

use super::nbt;
use crate::storage::upgrade::fixers::FIXERS;
use crate::storage::upgrade::{OLDEST, run};

const CURRENT: i32 = 5141;

fn chunk(status: &str, lit: bool) -> Value {
    json!({
        "yPos": -4, "Status": status, "isLightOn": lit,
        "sections": [{"Y": 0, "BlockLight": 1,
            "biomes": {"palette": ["minecraft:plains"]},
            "block_states": {"palette": [{"Name": "minecraft:grass"},
                {"Name": "minecraft:creaking_heart", "Properties": {"active": "false"}}]}}],
        "Heightmaps": {"WORLD_SURFACE": {"$longs": [0]}},
        "block_ticks": [{"i": "minecraft:chain"}],
        "fluid_ticks": [{"i": "minecraft:flowing_lava"}],
        "structures": {"starts": {"village": {"id": "village"}}, "References": {}},
    })
}

fn level() -> Value {
    json!({"Data": {"DayTime": {"$long": 9}, "Difficulty": 1, "SpawnX": 4,
        "BorderSize": 10.0, "GameRules": {"keepInventory": "true"},
        "enabled_features": ["minecraft:bundle"], "WorldGenSettings": {}}})
}

fn upgrade(kind: &str, data: &mut NbtCompound, from: i32, to: i32) {
    run::run(FIXERS, kind, from, to, data).unwrap();
}

fn same(kind: &str, start: &Value, from: i32, mid: i32) {
    let mut once = nbt(start);
    upgrade(kind, &mut once, from, CURRENT);
    let mut twice = nbt(start);
    upgrade(kind, &mut twice, from, mid);
    upgrade(kind, &mut twice, mid, CURRENT);
    assert_eq!(once, twice, "from {from} by way of {mid}");
}

proptest! {
    #[test]
    fn by_way_of_any_version_is_the_same(
        (from, mid) in (OLDEST..=CURRENT).prop_flat_map(|f| (Just(f), f..=CURRENT)),
        status in prop::sample::select(vec![
            "minecraft:full", "minecraft:noise", "minecraft:carvers",
            "minecraft:heightmaps", "minecraft:structure_starts",
        ]),
        lit: bool,
    ) {
        same(UPGRADE_CHUNK, &chunk(status, lit), from, mid);
        same(UPGRADE_LEVEL, &level(), from, mid);
    }
}
