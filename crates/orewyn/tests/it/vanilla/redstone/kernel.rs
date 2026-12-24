//! The same cases as `circuits.rs`, run by the kernel's block writer and tick queue with
//! `vanilla:blocks` and `vanilla:redstone`, as a running world runs them.

#![allow(clippy::unwrap_used, clippy::panic, reason = "a test")]

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use orewyn::kernel::sim::Sim;
use orewyn::kernel::{Providers, Settings};
use orewyn::model::item::{ContainerData, ItemData, ItemKind, ItemStack, ItemTable};
use orewyn::storage::anvil::VanillaContainers;
use orewyn::vanilla::blocks::VanillaBlocks;
use orewyn::vanilla::redstone::{RedstoneLive, Shape};
use orewyn::vanilla::worldgen::features::StateRegistry;
use orewyn_shared::world::{BlockPos, BlockRegistry, ChunkPos, Dimension, Formats, Strategy};
use serde_json::Value;

use super::circuits::{Rig, read, root, run};
use crate::common::flat::registry;

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla/26.4.1");

struct Vanilla {
    registry: BlockRegistry,
    states: StateRegistry,
    blocks: Arc<VanillaBlocks>,
    live: Arc<RedstoneLive>,
    /// The items that the cases name.
    items: ItemTable,
}

impl Vanilla {
    fn load() -> Self {
        let data = Path::new(DATA);
        let blocks = VanillaBlocks::load(data).unwrap();
        let live = Arc::new(RedstoneLive::new(&registry(), |state| {
            let (conductor, sturdy) = blocks.redstone_shape(state);
            Shape { conductor, sturdy }
        }));
        Self {
            registry: registry(),
            states: StateRegistry::load(data).unwrap(),
            blocks: Arc::new(blocks.with_live(Arc::<RedstoneLive>::clone(&live))),
            live,
            items: ItemTable::new(
                ["cobblestone", "stone", "dirt", "paper"]
                    .iter()
                    .zip(1..)
                    .map(|(name, id)| ItemKind::plain(format!("minecraft:{name}"), id, 64)),
            ),
        }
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
            job_budget: None,
        };
        let providers = Providers {
            blocks: vec![Arc::<VanillaBlocks>::clone(&self.blocks)],
            ..Providers::default()
        };
        // Every block of a case, with a chunk around it for what reaches further.
        let area: BTreeSet<ChunkPos> = case["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|b| {
                let [x, z] = [0, 2].map(|i| i32::try_from(b["at"][i].as_i64().unwrap()).unwrap());
                let at = ChunkPos::of_block(x, z);
                (-1..=1).flat_map(move |dx| {
                    (-1..=1).map(move |dz| ChunkPos {
                        x: at.x + dx,
                        z: at.z + dz,
                    })
                })
            })
            .collect();
        let mut sim = Sim::new(providers, settings, &area.into_iter().collect::<Vec<_>>()).unwrap();
        sim.set_items(Arc::new(ItemData {
            table: self.items.clone(),
            format: Some(Arc::new(VanillaContainers)),
            ..ItemData::default()
        }));
        sim
    }
}

struct Kernel<'a> {
    vanilla: &'a Vanilla,
    sim: Sim,
}

fn array(at: BlockPos) -> [i32; 3] {
    [at.x, at.y, at.z]
}

impl Rig for Kernel<'_> {
    fn parse(&self, text: &str) -> u32 {
        self.vanilla.states.parse(text).unwrap()
    }

    fn observe(&mut self, kind: &str, at: BlockPos) -> Value {
        let at = array(at);
        match kind {
            "state" => {
                let state = self.sim.state(at).unwrap();
                let registry = &self.vanilla.registry;
                let name = registry.block_name(state).unwrap();
                let info = registry.state(state).unwrap();
                let mut props: Vec<String> =
                    info.pairs().map(|(k, v)| format!("{k}={v}")).collect();
                props.sort();
                if props.is_empty() {
                    name.into()
                } else {
                    format!("{name}[{}]", props.join(",")).into()
                }
            }
            "output" => self.sim.comparator_output(at).into(),
            "slots" => {
                let mut items = self.sim.contents(at).items;
                items.sort_by_key(|i| i.0);
                items
                    .iter()
                    .map(|(slot, s)| format!("{slot} {} {}", s.kind.name, s.count))
                    .collect::<Vec<_>>()
                    .into()
            }
            "signal" => {
                let live = &self.vanilla.live;
                live.best_neighbor_signal(&mut self.sim.level(), at).into()
            }
            "quasi" => {
                let live = &self.vanilla.live;
                live.has_quasi_signal(&mut self.sim.level(), at).into()
            }
            other => panic!("unknown watch {other}"),
        }
    }

    fn place(&mut self, at: BlockPos, state: u32) {
        self.sim.place(array(at), state);
    }

    fn set(&mut self, at: BlockPos, state: u32) {
        self.sim.set(array(at), state);
    }

    fn use_block(&mut self, at: BlockPos) {
        self.sim.use_block(array(at), 180.0);
    }

    fn entities(&mut self, at: BlockPos, count: u32) {
        self.sim.stand(array(at), count);
    }

    fn step(&mut self) {
        self.sim.tick();
    }

    fn fill(&mut self, at: BlockPos, items: &Value) {
        let items = items
            .as_array()
            .unwrap()
            .iter()
            .map(|item| {
                let slot = u8::try_from(item[0].as_u64().unwrap()).unwrap();
                let count = u8::try_from(item[2].as_u64().unwrap()).unwrap();
                let kind = self.vanilla.items.get(item[1].as_str().unwrap()).unwrap();
                (slot, ItemStack::new(kind, count).unwrap())
            })
            .collect();
        self.sim.fill(
            array(at),
            &ContainerData {
                items,
                ..ContainerData::default()
            },
        );
    }
}

/// Runs every case of `root` and fails with the first difference of each.
fn matches_vanilla(root: &Path) {
    let vanilla = Vanilla::load();
    let mut paths: Vec<_> = std::fs::read_dir(root.join("cases"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    let failures: Vec<String> = paths
        .iter()
        .filter_map(|path| {
            let name = path.file_name().unwrap().to_str().unwrap();
            let case = read(path);
            let recording = read(&root.join("recordings").join(name));
            let mut rig = Kernel {
                vanilla: &vanilla,
                sim: vanilla.sim(&case),
            };
            // A primed TNT is an entity that does not exist yet.
            let tnt: Vec<&Value> = case["blocks"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|b| b["state"] == "minecraft:tnt")
                .map(|b| &b["at"])
                .collect();
            let skip = |item: &Value| item.get("state").is_some_and(|at| tnt.contains(&at));
            run(&mut rig, &case, &recording, &skip).map(|d| format!("{name}: {d}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_running_world_matches_vanilla_on_every_tick() {
    matches_vanilla(&root());
}

#[test]
fn items_move_between_containers_as_in_vanilla() {
    matches_vanilla(&root().with_file_name("transfer"));
}
