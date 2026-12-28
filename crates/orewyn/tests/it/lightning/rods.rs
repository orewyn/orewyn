//! Where a strike lands, column by column.

use std::path::Path;
use std::sync::Arc;

use orewyn::kernel::Providers;
use orewyn::kernel::sim::Sim;
use orewyn::vanilla::blocks::VanillaBlocks;
use orewyn::vanilla::worldgen::features::StateRegistry;
use serde_json::Value;

use super::{cases, empty_world, list, position};
use crate::common::flat;

/// The flat world of the recorder ends lower than the one here: its cases move up by this.
const UP: i32 = 113;

fn raised(at: &Value) -> [i32; 3] {
    let [x, y, z] = position(at);
    [x, y + UP, z]
}

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla/26.4.1");

fn sim(case: &Value) -> Sim {
    let vanilla = VanillaBlocks::load(Path::new(DATA)).unwrap();
    let providers = Providers {
        generator: Some(flat::flat()),
        blocks: vec![Arc::new(vanilla)],
        ..Providers::default()
    };
    let places = list(case, "blocks").iter().map(|b| position(&b["at"]));
    let from = position(&case["from"]);
    empty_world(providers, places.chain([from]))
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
