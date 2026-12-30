//! A world in one file holds each chunk once: loading every chunk for a running world shares
//! those of the image (#324).
//!
//! One test only: the counting allocator counts every thread.

#![allow(missing_docs, clippy::unwrap_used, reason = "a test file")]

use std::alloc::System;
use std::sync::Arc;

use orewyn_model::model::world_storage::WorldStorage;
use orewyn_shared::world::{
    Chunk, ChunkPos, Dimension, DimensionType, Formats, SectionLight, Strategy,
};
use orewyn_storage::{WholeWorld, WorldFile, WorldImage};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

const CHUNKS: i32 = 1024;

/// A format whose every file is a lit world of 32 by 32 chunks.
struct Flat;

impl WorldFile for Flat {
    fn decode(&self, _: &[u8], _: &DimensionType) -> Result<WorldImage, String> {
        let formats = Formats {
            blocks: Strategy::Blocks { global_bits: 15 },
            biomes: Strategy::Biomes { global_bits: 6 },
        };
        let mut image = WorldImage::default();
        for i in 0..CHUNKS {
            let pos = ChunkPos {
                x: i % 32,
                z: i / 32,
            };
            let mut chunk = Chunk::empty(pos, Dimension::OVERWORLD, formats, 0, 0);
            for x in 0..16 {
                chunk.set_block(pos.x * 16 + x, -64, pos.z * 16 + x, 1);
            }
            chunk.light.make_mut().sky.fill(SectionLight::Uniform(15));
            image.chunks.insert(pos, Arc::new(chunk));
        }
        Ok(image)
    }

    fn encode(&self, _: &WorldImage, _: &DimensionType) -> Result<Vec<u8>, String> {
        Ok(Vec::new())
    }
}

#[test]
fn a_loaded_world_costs_little_more_than_its_image() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    std::fs::write(&path, []).unwrap();
    let overworld = DimensionType {
        id: DimensionType::OVERWORLD.to_owned(),
        extent: Dimension::OVERWORLD,
        logical_height: 384,
        has_ceiling: false,
        ambient_light: 0.0,
    };
    let storage = WholeWorld::new(Flat);
    let region = Region::new(ALLOC);
    let live = || {
        let s = region.change();
        s.bytes_allocated + s.bytes_reallocated.unsigned_abs() - s.bytes_deallocated
    };
    storage
        .open("w", path.to_str().unwrap(), &overworld)
        .unwrap();
    let image = live();
    let all = storage.chunks("w").unwrap();
    let loaded = storage.load_shared("w", &all).unwrap();
    drop(all);
    let both = live();
    println!("{image} bytes for the image, {both} with every chunk loaded");
    assert_eq!(loaded.iter().flatten().count(), 1024);
    assert!(both <= image + image / 10, "{both} bytes, image {image}");
}
