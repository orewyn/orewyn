//! The vanilla blocks and redstone of a running world, and an empty world for a case.

#![allow(clippy::unwrap_used, reason = "a test")]

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use orewyn::kernel::sim::Sim;
use orewyn::kernel::{Providers, Settings};
use orewyn::model::item::{ItemData, ItemKind, ItemTable};
use orewyn::storage::anvil::VanillaContainers;
use orewyn::vanilla::blocks::VanillaBlocks;
use orewyn::vanilla::physics::VanillaPhysics;
use orewyn::vanilla::redstone::{RedstoneLive, Shape};
use orewyn::vanilla::worldgen::features::StateRegistry;
use orewyn_shared::world::{BlockRegistry, ChunkPos, Dimension, Formats, Strategy};
use serde_json::Value;

use crate::common::flat::registry;

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla/26.4.1");

pub struct Vanilla {
    pub registry: BlockRegistry,
    pub states: StateRegistry,
    blocks: Arc<VanillaBlocks>,
    pub live: Arc<RedstoneLive>,
    physics: Arc<VanillaPhysics>,
    /// The items that the cases name.
    pub items: ItemTable,
}

/// The items that the cases name, with the stack size and durability that matter to them.
fn items() -> ItemTable {
    let named = [
        ("cobblestone", 64, 0),
        ("stone", 64, 0),
        ("dirt", 64, 0),
        ("paper", 64, 0),
        ("bucket", 16, 0),
        ("water_bucket", 1, 0),
        ("lava_bucket", 1, 0),
        ("flint_and_steel", 1, 64),
    ];
    ItemTable::new(named.iter().zip(1..).map(|(&(name, stack, damage), id)| {
        let mut kind = ItemKind::plain(format!("minecraft:{name}"), id, stack);
        kind.max_damage = damage;
        kind
    }))
}

impl Vanilla {
    pub fn load() -> Self {
        let data = Path::new(DATA);
        let blocks = VanillaBlocks::load(data).unwrap();
        let live = Arc::new(RedstoneLive::new(&registry(), |state| {
            let (conductor, sturdy) = blocks.redstone_shape(state);
            Shape {
                conductor,
                sturdy,
                pushing: blocks.pushing(state),
            }
        }));
        let collision = std::fs::read_to_string(data.join("reports/collision.json")).unwrap();
        let physics = VanillaPhysics::from_report(&collision, &registry()).unwrap();
        Self {
            physics: Arc::new(physics),
            registry: registry(),
            states: StateRegistry::load(data).unwrap(),
            blocks: Arc::new(blocks.with_live(Arc::<RedstoneLive>::clone(&live))),
            live,
            items: items(),
        }
    }

    /// An empty world around the positions of a case.
    pub fn sim(&self, case: &Value) -> Sim {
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
            // Without physics there is no TNT entity, and TNT stays a block.
            physics: Some(Arc::<VanillaPhysics>::clone(&self.physics)),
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
