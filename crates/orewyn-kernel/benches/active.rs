//! What it costs a tick to keep the set of ticking chunks when one of 100 players, each far
//! from the others, crosses a chunk border. Run with
//! `cargo bench -p orewyn-kernel --bench active`.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use orewyn_kernel::{Providers, Settings, WorldChunks};
use orewyn_shared::world::provider::WorldCtx;
use orewyn_shared::world::{ChunkPos, Dimension, Formats, Preset, Strategy};

/// The default simulation distance.
const DISTANCE: i32 = 10;

fn world() -> WorldChunks {
    let ctx = WorldCtx {
        world: "orewyn:world".to_owned(),
        seed: 7,
        structures: false,
        dimension: "minecraft:overworld".to_owned(),
        preset: Preset::Normal,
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
        blocks: None,
        biome: 0,
        view_distance: DISTANCE.unsigned_abs(),
        unload_delay: 5,
        save_interval: 0,
        read_only: true,
        beside_ticks: false,
        max_chained_neighbor_updates: 1_000_000,
    };
    WorldChunks::new(ctx, Providers::default(), settings)
}

fn crossing(c: &mut Criterion) {
    let mut viewers: Vec<ChunkPos> = (0..100).map(|i| ChunkPos { x: i * 64, z: 0 }).collect();
    let mut chunks = world();
    chunks.active(viewers.clone(), DISTANCE);
    c.bench_function("one of 100 players crosses a border", |b| {
        b.iter(|| {
            if let Some(at) = viewers.get_mut(50) {
                at.z = 1 - at.z;
            }
            black_box(chunks.active(viewers.clone(), DISTANCE).blocks.len())
        });
    });
}

criterion_group!(benches, crossing);
criterion_main!(benches);
