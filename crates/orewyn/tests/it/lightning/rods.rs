//! Where a strike lands, column by column.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use orewyn::kernel::sim::Sim;
use orewyn::kernel::{Providers, Settings};
use orewyn::vanilla::blocks::VanillaBlocks;
use orewyn::vanilla::worldgen::features::StateRegistry;
use orewyn_shared::world::{ChunkPos, Dimension, Formats, Strategy};
use serde_json::Value;

use super::{cases, list, position};
use crate::common::flat::{self, registry};

/// The flat world of the recorder ends lower than the one here: its cases move up by this.
const UP: i32 = 113;

fn raised(at: &Value) -> [i32; 3] {
    let [x, y, z] = position(at);
    [x, y + UP, z]
}

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla/26.4.1");

fn sim(case: &Value) -> Sim {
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
    let vanilla = VanillaBlocks::load(Path::new(DATA)).unwrap();
    let providers = Providers {
        generator: Some(flat::flat()),
        blocks: vec![Arc::new(vanilla)],
        ..Providers::default()
    };
    let places = list(case, "blocks").iter().map(|b| position(&b["at"]));
    let from = position(&case["from"]);
    let area: BTreeSet<ChunkPos> = places
        .chain([from])
        .map(|[x, _, z]| ChunkPos::of_block(x, z))
        .collect();
    let area: Vec<ChunkPos> = area.into_iter().collect();
    Sim::new(providers, settings, &area).unwrap()
}

#[test]
fn a_strike_lands_where_vanilla_aims_it() {
    let states = StateRegistry::load(Path::new(DATA)).unwrap();
    for (case, recorded) in cases("targets") {
        let mut sim = sim(&case);
        for block in list(&case, "blocks") {
            let state = states.parse(block["state"].as_str().unwrap()).unwrap();
            sim.set(raised(&block["at"]), state);
        }
        sim.tick();
        let [x, _, z] = position(&case["from"]);
        let target = sim.lightning_target(x, z);
        assert_eq!(
            target,
            Some(raised(&recorded["target"])),
            "{}",
            case["name"]
        );
    }
}
