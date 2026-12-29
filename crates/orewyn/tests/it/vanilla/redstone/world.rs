//! The vanilla blocks and redstone of a running world, and an empty world for a case.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use orewyn::kernel::sim::Sim;
use orewyn::kernel::{Providers, Settings};
use orewyn::model::item::{
    Brewing, BrewingRecipe, ItemData, ItemKind, ItemStack, ItemTable, PotionIngredient, Recipes,
    Shaped, Shapeless, Song,
};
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
    physics: Arc<VanillaPhysics>,
    pub live: Arc<RedstoneLive>,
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
        ("oak_log", 64, 0),
        ("oak_planks", 64, 0),
        ("stick", 64, 0),
        ("milk_bucket", 1, 0),
        ("sugar", 64, 0),
        ("egg", 16, 0),
        ("wheat", 64, 0),
        ("cake", 1, 0),
        ("apple", 64, 0),
        ("honeycomb", 64, 0),
        ("writable_book", 1, 0),
        ("glowstone", 64, 0),
        ("shulker_box", 1, 0),
        ("red_shulker_box", 1, 0),
        ("book", 64, 0),
        ("enchanted_book", 1, 0),
        ("pumpkin_pie", 64, 0),
        ("bone_meal", 64, 0),
        ("nether_wart", 64, 0),
        ("glass_bottle", 64, 0),
        ("music_disc_11", 1, 0),
        ("potion", 1, 0),
        ("shears", 1, 238),
        ("powder_snow_bucket", 1, 0),
        ("honey_bottle", 16, 0),
    ];
    ItemTable::new(named.iter().zip(1..).map(|(&(name, stack, damage), id)| {
        let mut kind = ItemKind::plain(format!("minecraft:{name}"), id, stack);
        kind.max_damage = damage;
        if name == "milk_bucket" {
            kind.remainder = Some("minecraft:bucket".into());
        }
        if name == "pumpkin_pie" {
            kind.compost = 100;
        }
        if name == "music_disc_11" {
            // 71 seconds, and the second that vanilla plays past them.
            kind.song = Some(Song {
                id: 0,
                ticks: 1440,
                output: 11,
            });
        }
        kind
    }))
}

/// The recipes that the crafter cases use.
fn recipes(items: &ItemTable) -> Recipes {
    let id = |name: &str| items.get(&format!("minecraft:{name}")).unwrap().id;
    let one = |name: &str| Some([id(name)].into());
    let made = |name: &str, count| {
        let kind = items.get(&format!("minecraft:{name}")).unwrap();
        ItemStack::new(kind, count).unwrap()
    };
    let shaped = |width, pattern: Vec<_>, result: &str, count| Shaped {
        width,
        pattern,
        result: made(result, count),
    };
    let cake = [
        "milk_bucket",
        "milk_bucket",
        "milk_bucket",
        "sugar",
        "egg",
        "sugar",
    ];
    let cake = cake.into_iter().chain(["wheat"; 3]).map(one).collect();
    // The stand of the hopper cases takes nether wart and glass bottles.
    let any = |name: &str| PotionIngredient {
        item: id(name),
        potions: None,
    };
    let mut brewing = Brewing::default();
    brewing.add(BrewingRecipe {
        input: any("glass_bottle"),
        reagent: any("nether_wart"),
        result: made("glass_bottle", 1),
    });
    Recipes {
        brewing,
        shaped: vec![
            shaped(3, cake, "cake", 1),
            shaped(1, vec![one("oak_planks"), one("oak_planks")], "stick", 4),
        ],
        shapeless: vec![Shapeless {
            ingredients: vec![[id("oak_log")].into()],
            result: made("oak_planks", 4),
        }],
        ..Recipes::default()
    }
}

impl Vanilla {
    pub fn load() -> Self {
        let data = Path::new(DATA);
        let blocks = VanillaBlocks::load(data).unwrap();
        let collision = std::fs::read_to_string(data.join("reports/collision.json")).unwrap();
        let physics = VanillaPhysics::from_report(&collision, &registry()).unwrap();
        let live = Arc::new(RedstoneLive::new(&registry(), |state| {
            let (conductor, sturdy) = blocks.redstone_shape(state);
            Shape {
                conductor,
                sturdy,
                pushing: blocks.pushing(state),
                instrument: blocks.instrument(state),
            }
        }));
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
            lights_portals: true,
            beside_ticks: false,
            max_chained_neighbor_updates: 1_000_000,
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
            recipes: recipes(&self.items),
            format: Some(Arc::new(VanillaContainers)),
            ..ItemData::default()
        }));
        sim
    }
}
