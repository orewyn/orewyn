//! The memory budgets, counted by the allocator: what a change of one block allocates in a
//! chunk that readers hold (#322), what the block states of features keep allocated (#2688)
//! and what the recipe files that stay in memory take (#2690).
//!
//! One test only: the counting allocator counts every thread.

use std::alloc::System;
use std::path::Path;
use std::sync::Arc;

use orewyn::vanilla::worldgen::features::StateRegistry;
use orewyn::version::VERSION_NAME;
use orewyn_datapack::Content;
use orewyn_shared::world::{
    BlockEntity, BlockPos, Chunk, ChunkPos, Dimension, Formats, HeightmapKind, SectionLight,
    Status, Strategy,
};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

/// An overworld chunk as a village has it: eight sections of a dozen states, six heightmaps,
/// light, block entities and data that Orewyn does not understand.
fn village() -> Chunk {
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

/// The count and the bytes of the recipe files that are kept for the edits of plugins.
fn the_recipe_files() -> std::io::Result<(usize, usize)> {
    let version = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/vanilla")
        .join(VERSION_NAME);
    let mut content = Content::vanilla(&version)?;
    let recipes = std::mem::take(&mut content.recipes);
    let count = recipes.len();
    let region = Region::new(ALLOC);
    drop(recipes);
    Ok((count, region.change().bytes_deallocated))
}

#[test]
fn memory_stays_within_budget() {
    let buried = bytes_of_a_change(false);
    let top = bytes_of_a_change(true);
    println!("{buried} bytes for a block change, {top} with four new heightmaps");
    assert!(buried <= 4096, "{buried} bytes for one block change");
    assert!(top <= 6144, "{top} bytes with four new heightmaps");
    let recipes = the_recipe_files();
    println!("{recipes:?}: the recipe files and their bytes");
    let within = matches!(recipes, Ok((count, bytes)) if count > 1000 && bytes <= 1_000_000);
    assert!(within, "{recipes:?}: the recipe files and their bytes");

    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    let region = Region::new(ALLOC);
    let registry = StateRegistry::load(&dir).expect("run `cargo xtask extract-data`");
    let change = region.change();
    assert!(registry.len() > 20_000);
    // `stats_alloc` counts what a reallocation grows or shrinks in these two.
    let states = change.bytes_allocated - change.bytes_deallocated;
    println!("{states} bytes kept for the block states of features");
    assert!(states <= 3_350_000, "{states} bytes for the block states");
}
