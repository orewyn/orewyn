//! The memory budgets of `docs/design/performance.md`, counted by the allocator, so they do
//! not depend on the machine or its load: what the vanilla tables, the block states of
//! features, the recipe files, the tags and a lit chunk keep, what a change
//! of one block allocates in a chunk that readers hold, and what a start allocates. When a change lowers a figure, lower
//! its budget.
//!
//! One test only: the counting allocator counts every thread.

use std::alloc::System;
use std::path::Path;
use std::sync::Arc;

use orewyn::vanilla::light::{LightProps, VanillaLighting};
use orewyn::vanilla::worldgen::features::StateRegistry;
use orewyn_model::model::packed_chunk::PackedChunk;
use orewyn_shared::world::{
    BlockEntity, BlockPos, BlockRegistry, Chunk, ChunkPos, Dimension, Formats, HeightmapKind,
    SectionLight, Status, Strategy,
};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[path = "memory_cost/packages.rs"]
mod packages;
#[path = "memory_cost/start.rs"]
mod start;
#[path = "memory_cost/tags.rs"]
mod tags;

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

/// An overworld chunk with ground: eight sections of a dozen states and six heightmaps.
fn ground() -> Chunk {
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 15 },
        biomes: Strategy::Biomes { global_bits: 7 },
    };
    let pos = ChunkPos { x: 0, z: 0 };
    let mut chunk = Chunk::empty(pos, Dimension::OVERWORLD, formats, 0, 0);
    chunk.status = Status::Full;
    for i in 0..(16 * 16 * 128) {
        chunk.set_block(i % 16, -64 + i / 256, i / 16 % 16, (i % 12).cast_unsigned());
    }
    for kind in HeightmapKind::ALL {
        chunk.heightmaps.set_map(kind, [128; 256]);
    }
    chunk
}

/// The ground as a village has it: with light, block entities and data that Orewyn does not
/// understand.
fn village() -> Chunk {
    let mut chunk = ground();
    for light in chunk.light.make_mut().sky.iter_mut().take(10) {
        light.set(0, 0, 0, 7);
    }
    chunk.light.make_mut().block.fill(SectionLight::Uniform(0));
    for x in 0..16 {
        let pos = BlockPos { x, y: 0, z: 0 };
        let nbt = vec![0; 200];
        chunk
            .block_entities
            .make_mut()
            .insert(pos, BlockEntity { pos, nbt });
    }
    chunk.opaque = vec![0; 4096].into();
    chunk
}

/// A village chunk as a writing step leaves it: trees and ores scattered in the ground, a
/// surface that is not flat, and light that fades. The vanilla generator is a plugin of
/// Fallow, so this stands for one of its chunks.
fn decorated() -> Chunk {
    let mut chunk = village();
    let mut seed = 0x2545_F491_u32;
    let mut next = |below: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) % below
    };
    // 12 trees and 60 veins: blocks of one state close together.
    for i in 0..72 {
        let [x, z] = [next(12), next(12)].map(u32::cast_signed);
        let (y, size) = if i < 12 {
            (64, 60)
        } else {
            (next(100).cast_signed() - 60, 8)
        };
        for at in 0..size {
            let (dx, dy, dz) = (at % 4, at / 16, at / 4 % 4);
            chunk.set_block(x + dx, y + dy, z + dz, 12 + i % 20);
        }
    }
    for kind in HeightmapKind::ALL {
        let heights = std::array::from_fn(|_| 128 + u16::try_from(next(12)).unwrap_or(0));
        chunk.heightmaps.set_map(kind, heights);
    }
    // Sky light that fades down through the four sections under the surface, in the shade of
    // the trees.
    for light in chunk.light.make_mut().sky.iter_mut().skip(7).take(4) {
        let shade: [u8; 256] = std::array::from_fn(|_| u8::try_from(next(3)).unwrap_or(0));
        for (at, &shade) in (0..4096).zip(shade.iter().cycle()) {
            let (x, y, z) = (at % 16, at / 256, at / 16 % 16);
            let level = u8::try_from(y).unwrap_or(15).saturating_sub(shade);
            light.set(x, y, z, level);
        }
    }
    chunk.pack();
    chunk
}

/// The bytes that a change allocates while a reader holds the chunk. `top` also moves the
/// four heightmaps that the client reads, as a change of the highest block of a column does.
fn bytes_of_a_change(top: bool) -> usize {
    let mut held = Arc::new(village());
    let reader = Arc::clone(&held);
    let before = village();
    let region = Region::new(ALLOC);
    let chunk = Arc::make_mut(&mut held);
    assert!(chunk.set_block(5, -30, 5, 3).is_some());
    if top {
        for kind in &HeightmapKind::ALL[2..] {
            chunk.heightmaps.set_map(*kind, [129; 256]);
        }
    }
    let change = region.change();
    assert_eq!(*reader, before, "a reader sees the chunk as it was");
    assert_ne!(reader.block(5, -30, 5), held.block(5, -30, 5));
    change.bytes_allocated + change.bytes_reallocated.unsigned_abs()
}

/// What `work` leaves allocated, in bytes, with what it made.
fn kept<T>(work: impl FnOnce() -> T) -> (usize, T) {
    let region = Region::new(ALLOC);
    let made = work();
    let change = region.change();
    // A reallocation is already in one of these two.
    let bytes = change.bytes_allocated;
    (bytes.saturating_sub(change.bytes_deallocated), made)
}

/// What the block registry and the light table, the block states of features, the recipe files
/// and one lit chunk keep. All but the chunk are read from an
/// extraction.
fn what_stays(version: &Path) -> anyhow::Result<[usize; 4]> {
    let (states, registry) = kept(|| StateRegistry::load(version));
    anyhow::ensure!(registry?.len() > 20_000, "the block states are missing");
    let report = |name: &str| std::fs::read_to_string(version.join("reports").join(name));
    let (tables, read) = kept(|| {
        let blocks = BlockRegistry::from_report(&report("blocks.json")?)?;
        let light = LightProps::from_report(&report("light.json")?).map_err(anyhow::Error::msg)?;
        anyhow::Ok((blocks, Arc::new(light)))
    });
    let (_blocks, light) = read?;
    let mut content = orewyn_datapack::Content::vanilla(version)?;
    // What dropping them gives back is what they kept.
    let files = std::mem::take(&mut content.recipes);
    anyhow::ensure!(files.len() > 1000, "the recipe files are missing");
    let region = Region::new(ALLOC);
    drop(files);
    let recipes = region.change().bytes_deallocated;
    let lighting = VanillaLighting::new(light);
    let lit = || {
        let mut chunk = ground();
        chunk.pack();
        let light = lighting
            .light_chunk(&chunk, &[])
            .map_err(anyhow::Error::msg)?;
        chunk.light = light.into();
        anyhow::Ok(chunk)
    };
    // Once first, for the work space that the lighting keeps.
    drop(lit()?);
    let (chunk, held) = kept(lit);
    let _held = held?;
    Ok([tables, states, recipes, chunk])
}

#[test]
fn memory_stays_within_the_documented_budgets() {
    let buried = bytes_of_a_change(false);
    let top = bytes_of_a_change(true);
    println!("{buried} bytes for a block change, {top} with four new heightmaps");
    assert!(buried <= 4096, "{buried} bytes for one block change");
    assert!(top <= 6144, "{top} bytes with four new heightmaps");

    let chunk = decorated();
    let (held, packed) = kept(|| PackedChunk::new(chunk.clone()).expect("zstd"));
    println!("a decorated chunk is held in {held} bytes");
    assert_eq!(packed.unpack().expect("unpacks"), chunk);
    assert!(held <= 9000, "a decorated chunk is held in {held} bytes");

    let (held, more) = packages::kept_for_more_bytes().expect("run `cargo xtask plugins`");
    println!("{held} bytes kept for {more} more bytes of packages");
    // Under 0.05 bytes for each byte.
    assert!(held * 20 < more, "{held} bytes kept for {more} of packages");

    let version = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    let [tables, states, recipes, chunk] =
        what_stays(&version).expect("run `cargo xtask extract-data`");
    println!(
        "tables {tables} bytes, block states of features {states}, recipe files {recipes}, \
         a lit chunk {chunk}"
    );
    assert!(tables <= 2_700_000, "the tables keep {tables} bytes");
    assert!(states <= 3_350_000, "{states} bytes for the block states");
    assert!(
        recipes <= 1_000_000,
        "the recipe files keep {recipes} bytes"
    );
    assert!(chunk <= 26_000, "a lit chunk keeps {chunk} bytes");

    let [tags, readers] = tags::kept_for_tags(&version).expect("the tags of the extraction");
    println!("the tags keep {tags} bytes, and their readers {readers} more");
    assert!(
        tags + readers <= 700_000,
        "{tags} bytes of tags and {readers} of their readers"
    );

    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let [allocations, bytes] = start::of_a_start(&data).expect("an instance starts");
    println!("a start allocates {bytes} bytes in {allocations} allocations");
    assert!(
        allocations <= 850_000,
        "{allocations} allocations for a start"
    );
    assert!(bytes <= 90_000_000, "a start allocates {bytes} bytes");
}
