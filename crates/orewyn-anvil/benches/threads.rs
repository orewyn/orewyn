//! The chunks of one world, loaded and saved by one thread and by four, in the batches that
//! the kernel hands its workers.

#![allow(missing_docs, clippy::unwrap_used, reason = "benchmark harness")]

use std::sync::atomic::{AtomicUsize, Ordering};

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use orewyn_anvil::{AnvilStorage, ChunkCodec, Registries};
use orewyn_model::model::world_storage::WorldStorage;
use orewyn_shared::world::{
    BiomeRegistry, BlockRegistry, Chunk, ChunkPos, Dimension, DimensionType, Status,
};

const WORLD: &str = "orewyn:world";
const LOAD_BATCH: usize = 16;
const SAVE_BATCH: usize = 32;

const REPORT: &str = r#"{
  "minecraft:air": {"states": [{"id": 0, "default": true}]},
  "minecraft:stone": {"states": [{"id": 1, "default": true}]},
  "minecraft:oak_log": {"properties": {"axis": ["x","y","z"]}, "states": [
    {"id": 2, "properties": {"axis": "x"}},
    {"id": 3, "default": true, "properties": {"axis": "y"}},
    {"id": 4, "properties": {"axis": "z"}}]}
}"#;

fn codec() -> ChunkCodec {
    let biomes = ["minecraft:plains"].map(String::from).to_vec();
    ChunkCodec {
        registries: Registries {
            blocks: BlockRegistry::from_report(REPORT).unwrap(),
            biomes: BiomeRegistry::new(biomes),
        },
        dimension: Dimension::OVERWORLD,
        data_version: 5141,
    }
}

/// Eight sections of mixed blocks, about what the ground of an overworld chunk holds.
fn chunk(codec: &ChunkCodec, pos: ChunkPos) -> Chunk {
    let formats = codec.registries.formats();
    let mut chunk = Chunk::empty(pos, codec.dimension, formats, 0, 0);
    chunk.status = Status::Full;
    let mut state = 0x1234_5678_u32;
    for y in -64..64 {
        for z in 0..16 {
            for x in 0..16 {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let block = if state >> 28 == 0 { state >> 24 & 3 } else { 1 };
                chunk.set_block(pos.x * 16 + x, y, pos.z * 16 + z, block);
            }
        }
    }
    chunk
}

/// Hands the batches of `items` to `threads` threads until none is left.
fn spread<T: Sync>(items: &[T], size: usize, threads: usize, work: impl Fn(&[T]) + Sync) {
    let batches: Vec<&[T]> = items.chunks(size).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(batch) = batches.get(next.fetch_add(1, Ordering::Relaxed)) {
                    work(batch);
                }
            });
        }
    });
}

fn threads(c: &mut Criterion) {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let storage = AnvilStorage::new(codec());
    let overworld = DimensionType {
        id: DimensionType::OVERWORLD.to_owned(),
        extent: Dimension::OVERWORLD,
        logical_height: 384,
        has_ceiling: false,
        ambient_light: 0.0,
    };
    let path = dir.path().to_str().unwrap();
    storage.open(WORLD, path, &overworld).unwrap();
    // 1,024 chunks around the spawn point, in four region files.
    let positions: Vec<ChunkPos> = (-16..16)
        .flat_map(|z| (-16..16).map(move |x| ChunkPos { x, z }))
        .collect();
    let codec = codec();
    let chunks: Vec<Chunk> = positions.iter().map(|p| chunk(&codec, *p)).collect();
    storage.save(WORLD, &chunks).unwrap();
    let mut group = c.benchmark_group("anvil-1024");
    group.sample_size(10);
    for count in [1, 4] {
        group.bench_function(BenchmarkId::new("load", count), |b| {
            b.iter(|| {
                spread(&positions, LOAD_BATCH, count, |batch| {
                    storage.load(WORLD, batch).unwrap();
                });
            });
        });
        group.bench_function(BenchmarkId::new("save", count), |b| {
            b.iter(|| {
                spread(&chunks, SAVE_BATCH, count, |batch| {
                    storage.save(WORLD, batch).unwrap();
                });
            });
        });
    }
    group.finish();
}

criterion_group!(benches, threads);
criterion_main!(benches);
