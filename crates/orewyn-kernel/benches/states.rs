//! What it costs the kernel to find who answers for a block state, and what the state is. It asks
//! for these at least 13 times for each block that is set. Run with
//! `cargo bench -p orewyn-kernel`.

use std::hint::black_box;
use std::sync::Arc;

use criterion::{Criterion, criterion_group, criterion_main};
use orewyn_kernel::{Providers, Settings, WorldChunks};
use orewyn_shared::world::behaviour::{
    BlockBehaviour, BlockView, Builds, Grows, Placed, Placement, Pos, Side, Stamps, TakesHits,
    Traits,
};
use orewyn_shared::world::provider::WorldCtx;
use orewyn_shared::world::{BlockRegistry, Dimension, Formats, Preset, Strategy};

/// About as many blocks as vanilla has, each with about as many states as its states per block.
const BLOCKS: u32 = 1_000;
const STATES: u32 = 28;

struct Stone;

impl Builds for Stone {}
impl Grows for Stone {}
impl Stamps for Stone {}
impl TakesHits for Stone {}

impl BlockBehaviour for Stone {
    fn claims(&self, block: &str) -> bool {
        block.starts_with("minecraft:")
    }

    fn place(&self, _: &dyn BlockView, _: &Placement<'_>) -> Placed {
        Placed::NotMine
    }

    fn update_shape(&self, _: &dyn BlockView, _: Pos, state: u32, _: Side, _: u32) -> u32 {
        state
    }

    fn traits(&self, _: u32) -> Traits {
        Traits {
            hardness: 1.5,
            needs_tool: true,
            full_cube: true,
            blocks_motion: true,
            fluid: false,
            leaves: false,
            replaceable: false,
            conductor: true,
        }
    }
}

fn registry() -> Option<BlockRegistry> {
    let blocks: Vec<String> = (0..BLOCKS)
        .map(|block| {
            let states: Vec<String> = (0..STATES)
                .map(|s| {
                    let id = block * STATES + s;
                    let default = s == 0;
                    format!(r#"{{"id":{id},"default":{default},"properties":{{"age":"{s}"}}}}"#)
                })
                .collect();
            let states = states.join(",");
            format!(r#""minecraft:block_{block:04}":{{"states":[{states}]}}"#)
        })
        .collect();
    BlockRegistry::from_report(&format!("{{{}}}", blocks.join(","))).ok()
}

fn world(registry: BlockRegistry) -> WorldChunks {
    let ctx = WorldCtx {
        world: "orewyn:world".to_owned(),
        seed: 7,
        structures: false,
        dimension: "minecraft:overworld".to_owned(),
        preset: Preset::Normal,
    };
    let providers = Providers {
        blocks: vec![Arc::new(Stone)],
        ..Providers::default()
    };
    let settings = Settings {
        dimension_type: "minecraft:overworld".to_owned(),
        dimension: Dimension {
            min_y: -64,
            height: 384,
            sky_light: true,
        },
        formats: Formats {
            blocks: Strategy::Blocks { global_bits: 15 },
            biomes: Strategy::Biomes { global_bits: 6 },
        },
        air: 0,
        blocks: Some(Arc::new(registry)),
        biome: 0,
        view_distance: 1,
        unload_delay: 5,
        save_interval: 0,
        read_only: true,
        lights_portals: true,
        beside_ticks: false,
        max_chained_neighbor_updates: 1_000_000,
    };
    WorldChunks::new(ctx, providers, settings)
}

fn states(criterion: &mut Criterion) {
    let Some(registry) = registry() else {
        return;
    };
    let count = BLOCKS * STATES;
    let world = world(registry);
    // A step through the states that shares no factor with their count, so no two calls in a
    // row read neighbouring entries.
    let mut state = 0;
    // Without a division, which would cost as much as what is measured.
    let mut next = move || {
        state += 4_801;
        if state >= count {
            state -= count;
        }
        state
    };
    criterion.bench_function("behaviour", |b| {
        b.iter(|| world.behaviour(black_box(next())).is_some());
    });
    criterion.bench_function("traits", |b| {
        b.iter(|| world.traits(black_box(next())));
    });
}

criterion_group!(benches, states);
criterion_main!(benches);
