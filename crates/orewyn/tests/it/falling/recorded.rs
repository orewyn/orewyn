//! Every case of `tests/falling`, compared tick by tick with what vanilla did.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use orewyn::kernel::sim::Sim;
use orewyn::kernel::{Providers, Settings};
use orewyn::vanilla::blocks::VanillaBlocks;
use orewyn::vanilla::physics::VanillaPhysics;
use orewyn::vanilla::worldgen::features::StateRegistry;
use orewyn_shared::world::{ChunkPos, Dimension, Formats, Strategy};
use serde_json::Value;

use crate::common::flat::registry;

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla/26.4.1");

fn position(v: &Value) -> [i32; 3] {
    [0, 1, 2].map(|i| i32::try_from(v[i].as_i64().unwrap()).unwrap())
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().unwrap()
}

struct Vanilla {
    states: StateRegistry,
    blocks: Arc<VanillaBlocks>,
    physics: Arc<VanillaPhysics>,
}

impl Vanilla {
    fn load() -> Self {
        let collision = fs::read_to_string(format!("{DATA}/reports/collision.json")).unwrap();
        Self {
            states: StateRegistry::load(Path::new(DATA)).unwrap(),
            blocks: Arc::new(VanillaBlocks::load(Path::new(DATA)).unwrap()),
            physics: Arc::new(VanillaPhysics::from_report(&collision, &registry()).unwrap()),
        }
    }

    fn parse(&self, text: &Value) -> u32 {
        self.states.parse(text.as_str().unwrap()).unwrap()
    }

    /// An empty world around the positions of a case.
    fn sim(&self, case: &Value) -> Sim {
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
        let providers = Providers {
            blocks: vec![Arc::<VanillaBlocks>::clone(&self.blocks)],
            physics: Some(Arc::<VanillaPhysics>::clone(&self.physics)),
            ..Providers::default()
        };
        let area: BTreeSet<ChunkPos> = list(case, "blocks")
            .iter()
            .map(|b| position(&b["at"]))
            .map(|[x, _, z]| ChunkPos::of_block(x, z))
            .collect();
        let area: Vec<ChunkPos> = area.into_iter().collect();
        Sim::new(providers, settings, &area).unwrap()
    }

    /// The first tick where a case differs from the recording.
    // complexity: 26, from before the limit (#1446)
    fn run(&self, case: &Value, recording: &Value) -> Option<String> {
        let mut sim = self.sim(case);
        for block in list(case, "blocks") {
            sim.set(position(&block["at"]), self.parse(&block["state"]));
        }
        for (tick, seen) in list(recording, "ticks").iter().enumerate() {
            if tick > 0 {
                for action in list(case, "actions") {
                    if action["tick"].as_u64() == Some(tick as u64 - 1) {
                        let at = position(&action["at"]);
                        if action["do"] == "explode" {
                            explode(&mut sim, at, action);
                            continue;
                        }
                        let state = match action["do"].as_str().unwrap() {
                            "break" => 0,
                            "set" => self.parse(&action["state"]),
                            other => panic!("unknown action {other}"),
                        };
                        sim.set(at, state);
                    }
                }
                sim.tick();
            }
            for (watch, want) in list(case, "watch").iter().zip(seen.as_array().unwrap()) {
                let at = position(&watch["state"]);
                let got = sim.state(at).unwrap();
                if got != self.parse(want) {
                    return Some(format!("tick {tick} at {at:?}: {got} is not {want}"));
                }
            }
        }
        None
    }
}

#[test]
fn every_case_falls_as_in_vanilla() {
    let vanilla = Vanilla::load();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/falling");
    let read = |path: &Path| -> Value {
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    };
    let mut cases: Vec<_> = fs::read_dir(dir.join("cases"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    cases.sort();
    assert!(!cases.is_empty());
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|path| {
            let name = path.file_name().unwrap();
            let recording = read(&dir.join("recordings").join(name));
            let why = vanilla.run(&read(path), &recording)?;
            Some(format!("{}: {why}", name.display()))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// TNT that stands on the block at `at` explodes, as the oracle does it.
#[allow(clippy::cast_possible_truncation, reason = "a radius")]
fn explode(sim: &mut Sim, [x, y, z]: [i32; 3], action: &Value) {
    let center = [
        f64::from(x) + 0.5,
        f64::from(y) + 0.06125,
        f64::from(z) + 0.5,
    ];
    let radius = action["radius"].as_f64().unwrap() as f32;
    sim.explode(center, radius, action["seed"].as_i64().unwrap());
}
