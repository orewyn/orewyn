//! What lightning does, replayed from what the vanilla server did with the cases of
//! `tests/vanilla/lightning` (issue #878).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

mod advancements;
mod mobs;
mod plugins;
mod rides;
mod rods;
mod struck;

use std::collections::BTreeSet;
use std::fs;
use std::sync::Arc;

use orewyn::kernel::sim::Sim;
use orewyn::kernel::{Providers, Settings};
use orewyn_shared::world::{ChunkPos, Dimension, Formats, Strategy};
use serde_json::Value;

use crate::common::flat::registry;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vanilla/lightning");

/// The cases of a file, each with what vanilla did.
fn cases(file: &str) -> Vec<(Value, Value)> {
    let read = |part: &str| -> Value {
        let text = fs::read_to_string(format!("{DIR}/{part}/{file}.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    };
    let (specs, recorded) = (read("cases"), read("recordings"));
    let specs = specs.as_array().unwrap();
    let recorded = recorded["cases"].as_array().unwrap();
    assert_eq!(
        specs.len(),
        recorded.len(),
        "the {file} recording does not match its cases"
    );
    let pairs = specs.iter().zip(recorded);
    pairs
        .map(|(s, r)| {
            assert_eq!(
                s["name"], r["name"],
                "the {file} recording does not match its cases"
            );
            (s.clone(), r.clone())
        })
        .collect()
}

pub(crate) fn position(v: &Value) -> [i32; 3] {
    [0, 1, 2].map(|i| i32::try_from(v[i].as_i64().unwrap()).unwrap())
}

pub(crate) fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().unwrap()
}

/// An empty world of the Overworld's height around `places`.
pub(crate) fn empty_world(providers: Providers, places: impl Iterator<Item = [i32; 3]>) -> Sim {
    let blocks = registry();
    let formats = Formats {
        blocks: Strategy::Blocks {
            global_bits: blocks.global_bits(),
        },
        biomes: Strategy::Biomes { global_bits: 7 },
    };
    let settings = Settings {
        dimension_type: "minecraft:overworld".to_owned(),
        dimension: Dimension {
            min_y: -64,
            height: 384,
            sky_light: true,
        },
        formats,
        air: 0,
        blocks: Some(Arc::new(blocks)),
        biome: 0,
        view_distance: 1,
        unload_delay: 1000,
        save_interval: 0,
        read_only: false,
        lights_portals: true,
        beside_ticks: false,
    };
    let area: BTreeSet<ChunkPos> = places.map(|[x, _, z]| ChunkPos::of_block(x, z)).collect();
    let area: Vec<ChunkPos> = area.into_iter().collect();
    Sim::new(providers, settings, &area).unwrap()
}
