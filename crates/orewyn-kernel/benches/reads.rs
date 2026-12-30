//! What it costs a block hook to read the 3 x 3 x 3 blocks around a position in a loaded world.
//! Criterion reports the time of each read as the throughput. Run with
//! `cargo bench -p orewyn-kernel --bench reads`.

use std::hint::black_box;
use std::sync::Arc;

use criterion::measurement::WallTime;
use criterion::{BenchmarkGroup, Criterion, Throughput, criterion_group, criterion_main};
use orewyn_kernel::{Pool, Providers, Settings, WorldChunks};
use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{
    BlockPos, Chunk, ChunkPos, Dimension, Formats, Preset, Status, StatusPlan, Strategy,
};

/// Chunks in each direction of the player, about as many as one player keeps loaded.
const VIEW: i32 = 8;

/// Ground of a few block states, so that a read goes through a palette.
struct Ground;

impl WorldGenerator for Ground {
    fn plan(&self, _: &WorldCtx) -> StatusPlan {
        StatusPlan::single(Status::Features)
    }

    fn generate(
        &self,
        _: &WorldCtx,
        mut chunk: Chunk,
        _: Status,
        _: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let (x, z) = (chunk.pos.x * 16, chunk.pos.z * 16);
        for (dx, dy, dz) in (0..16 * 16 * 16).map(|i| (i % 16, i / 256, i / 16 % 16)) {
            let state = u32::from((dx + dy + dz) % 7 == 0) + u32::from(dy % 5 == 0) * 2;
            let _ = chunk.set_block(x + dx, -48 + dy, z + dz, state);
        }
        Ok(chunk)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<BlockPos> {
        None
    }
}

fn world() -> WorldChunks {
    let ctx = WorldCtx {
        world: "orewyn:world".to_owned(),
        seed: 7,
        structures: false,
        dimension: "minecraft:overworld".to_owned(),
        preset: Preset::Normal,
    };
    let providers = Providers {
        generator: Some(Arc::new(Ground)),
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
        blocks: None,
        biome: 0,
        view_distance: VIEW.unsigned_abs(),
        unload_delay: 5,
        save_interval: 0,
        read_only: true,
        lights_portals: true,
        beside_ticks: false,
        max_chained_neighbor_updates: 1_000_000,
    };
    let mut world = WorldChunks::new(ctx, providers, settings);
    let (pool, viewers) = (Pool::single(), [ChunkPos { x: 0, z: 0 }]);
    let mut idle = 0;
    while idle < 5 {
        idle = if world.tick(&pool, &viewers).ready.is_empty() {
            idle + 1
        } else {
            0
        };
    }
    world
}

/// The sum of what `read` gives for the 27 blocks around `centre`.
fn around([x, y, z]: Pos, read: impl Fn(Pos) -> u32) -> u32 {
    let mut sum = 0;
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                sum += read([x + dx, y + dy, z + dz]);
            }
        }
    }
    sum
}

/// Centres that walk over the middle of the loaded world, across chunk borders as often as
/// hooks meet them.
fn centres() -> impl FnMut() -> Pos {
    let mut at = 0;
    move || {
        at = (at + 37) % (64 * 64);
        [at % 64 - 32, -40, at / 64 - 32]
    }
}

/// Times one kind of read from the world, which searches its chunk map for each, and as a
/// hook reads.
fn both(
    group: &mut BenchmarkGroup<'_, WallTime>,
    world: &WorldChunks,
    name: &str,
    read: impl Fn(&dyn BlockView, Pos) -> u32 + Copy,
) {
    let mut next = centres();
    group.bench_function(format!("{name}/world"), |b| {
        b.iter(|| {
            let view: &dyn BlockView = black_box(world);
            around(black_box(next()), |p| read(view, p))
        });
    });
    group.bench_function(format!("{name}/near"), |b| {
        b.iter(|| {
            let near = black_box(world).near();
            let view: &dyn BlockView = black_box(&near);
            around(black_box(next()), |p| read(view, p))
        });
    });
}

fn reads(criterion: &mut Criterion) {
    let world = world();
    assert!(world.state([40, -40, 40]).is_some(), "the world is loaded");
    let mut group = criterion.benchmark_group("around");
    group.throughput(Throughput::Elements(27));
    both(&mut group, &world, "state", |view, p| {
        view.state(p).unwrap_or(0)
    });
    both(&mut group, &world, "light", |view, p| {
        u32::from(view.light(p).map_or(0, |l| l.0))
    });
    both(&mut group, &world, "biome", |view, p| {
        view.biome(p).unwrap_or(0)
    });
    group.finish();
}

criterion_group!(benches, reads);
criterion_main!(benches);
