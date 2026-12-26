//! The memory gate: the bytes that stay allocated for the vanilla tables and advancement files,
//! for the generator of each worker and for each loaded chunk, against a budget
//! ([ADR 0266](../../../docs/adr/0266-tables-are-shared-and-chunks-are-packed.md)). The figures are counted
//! by the allocator, so they do not depend on the machine or its load. When a change lowers a
//! figure, lower its budget.
//!
//! One test only: the counting allocator counts every thread of the test binary.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stderr,
    reason = "tests fail loudly and print what they measure"
)]

use std::alloc::System;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use orewyn::vanilla::light::{LightProps, VanillaLighting};
use orewyn::vanilla::progress::catalogue::Source;
use orewyn::vanilla::worldgen::provider::VanillaOverworld;
use orewyn_shared::world::provider::{WorldCtx, WorldGenerator};
use orewyn_shared::world::{
    BiomeRegistry, BlockRegistry, Chunk, ChunkPos, Dimension, Formats, Status, Strategy,
};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

/// The block states and the light properties of every state. One copy of the states took
/// 12.4 MB, and the instance held three.
const TABLES: usize = 2_700_000;
/// The first generator of a seed, with the tables that all generators share. It took 6.1 MB
/// before features; the block states and tags that features read are 4.8 MB of it now.
// ponytail: features keep their own table of the block states. Upgrade path: read them from
// the block registry of the instance, which holds the same states.
const FIRST_GENERATOR: usize = 10_500_000;
/// The generator of one more worker, with nothing in its caches. It took 5.9 MB before the
/// tables were shared, and 5.4 MB with features before their library was. 0.8 MB of it is the
/// work space that the lighting keeps for each worker.
const NEXT_GENERATOR: usize = 1_750_000;
/// One generated and lit chunk of the overworld, as the kernel keeps it. It took 50 KB before
/// the kernel packed what a generator returns.
const CHUNK: usize = 33_000;
/// Vanilla's advancement files and tags, which the instance keeps for the advancements that
/// plugins add. With the files as trees of JSON values it took 12 MB.
const ADVANCEMENTS: usize = 2_700_000;
/// The side of the square of chunks that the chunk figure is the mean of.
const SIDE: i32 = 6;

/// The bytes that `work` leaves allocated, with what it made.
fn kept<T>(work: impl FnOnce() -> T) -> (usize, T) {
    let region = Region::new(ALLOC);
    let made = work();
    let change = region.change();
    (
        change
            .bytes_allocated
            .saturating_sub(change.bytes_deallocated),
        made,
    )
}

struct World {
    generator: VanillaOverworld,
    lighting: VanillaLighting,
    formats: Formats,
    air: u32,
    ctx: WorldCtx,
}

impl World {
    fn read(dir: &Path) -> Self {
        let text = |file: &str| std::fs::read_to_string(dir.join(file)).unwrap();
        let blocks = Arc::new(BlockRegistry::from_report(&text("reports/blocks.json")).unwrap());
        let light = LightProps::from_report(&text("reports/light.json")).unwrap();
        let mut names: Vec<String> = std::fs::read_dir(dir.join("data/minecraft/worldgen/biome"))
            .unwrap()
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().into_string().ok()?;
                Some(format!("minecraft:{}", name.strip_suffix(".json")?))
            })
            .collect();
        names.sort();
        let biomes = BiomeRegistry::new(names);
        Self {
            formats: Formats {
                blocks: Strategy::Blocks {
                    global_bits: blocks.global_bits(),
                },
                biomes: Strategy::Biomes {
                    global_bits: biomes.global_bits(),
                },
            },
            air: blocks.state_id("minecraft:air", &[]).unwrap(),
            lighting: VanillaLighting::new(Arc::new(light)),
            generator: VanillaOverworld::new(dir.to_path_buf(), blocks, biomes),
            ctx: WorldCtx {
                world: "orewyn:world".to_owned(),
                seed: 1,
                structures: true,
                dimension: "minecraft:overworld".to_owned(),
                preset: orewyn_shared::world::Preset::Normal,
            },
        }
    }

    /// A chunk as the kernel keeps it: generated, packed, then lit.
    fn chunk(&self, x: i32, z: i32) -> Chunk {
        let empty = Chunk::empty(
            ChunkPos { x, z },
            Dimension::OVERWORLD,
            self.formats,
            self.air,
            0,
        );
        let mut chunk = self
            .generator
            .generate(&self.ctx, empty, Status::Carvers, &[])
            .unwrap();
        chunk.pack();
        chunk.light = self.lighting.light_chunk(&chunk, &[]).unwrap();
        chunk.status = Status::Full;
        chunk
    }
}

#[test]
fn the_tables_a_generator_and_a_chunk_stay_within_their_memory_budget() {
    let dir = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1"
    ));
    if !dir.exists() {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    }
    let (tables, world) = kept(|| World::read(&dir));
    let (advancements, source) = kept(|| Source::load(&dir).unwrap());
    drop(source);
    // The first chunk builds the generator of this thread.
    let (first, ()) = kept(|| drop(world.chunk(100, 100)));
    let (next, ()) = std::thread::scope(|scope| {
        let worker = scope.spawn(|| kept(|| drop(world.chunk(100, 101))));
        worker.join().unwrap()
    });
    let square = || {
        let all = (0..SIDE).flat_map(|z| (0..SIDE).map(move |x| (x, z)));
        all.map(|(x, z)| Arc::new(world.chunk(x, z)))
            .collect::<Vec<_>>()
    };
    // Once for the caches of the generator, so that the second time counts the chunks alone.
    drop(square());
    let (chunks, held) = kept(square);
    let chunk = chunks / held.len();
    eprintln!(
        "tables {tables} bytes, first generator {first}, next generator {next}, a chunk {chunk}, \
         advancements {advancements}"
    );
    assert!(
        advancements <= ADVANCEMENTS,
        "the advancement files keep {advancements} bytes"
    );
    assert!(tables <= TABLES, "the tables keep {tables} bytes");
    assert!(
        first <= FIRST_GENERATOR,
        "the first generator keeps {first} bytes"
    );
    assert!(
        next <= NEXT_GENERATOR,
        "one more generator keeps {next} bytes"
    );
    assert!(chunk <= CHUNK, "a chunk keeps {chunk} bytes");
}
