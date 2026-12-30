//! What a save allocates for each chunk: it shares the chunk, builds no tree for what every
//! chunk has and reuses its buffers (#321).
//!
//! One test only: the counting allocator counts every thread.

#![allow(missing_docs, clippy::unwrap_used, reason = "a test file")]

use std::alloc::System;
use std::sync::Arc;

use orewyn_anvil::{AnvilStorage, ChunkCodec, Registries};
use orewyn_model::model::saving::{Held, Saving};
use orewyn_model::model::world_storage::WorldStorage;
use orewyn_shared::world::{
    BiomeRegistry, BlockRegistry, Chunk, ChunkPos, Dimension, DimensionType, SectionLight, Status,
};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

const REPORT: &str = r#"{
  "minecraft:air": {"states": [{"id": 0, "default": true}]},
  "minecraft:bedrock": {"states": [{"id": 1, "default": true}]},
  "minecraft:dirt": {"states": [{"id": 2, "default": true}]},
  "minecraft:grass_block": {"properties": {"snowy": ["true","false"]}, "states": [
    {"id": 3, "properties": {"snowy": "true"}},
    {"id": 4, "default": true, "properties": {"snowy": "false"}}]}
}"#;

// twin: the benchmark and this test are two programs that share no module.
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

/// A lit chunk of a flat world: bedrock, two layers of dirt and grass.
fn flat(x: i32) -> Saving {
    let codec = codec();
    let formats = codec.registries.formats();
    let mut chunk = Chunk::empty(ChunkPos { x, z: 0 }, codec.dimension, formats, 0, 0);
    chunk.status = Status::Full;
    for (y, block) in [(-64, 1), (-63, 2), (-62, 2), (-61, 4)] {
        for i in 0..256 {
            chunk.set_block(x * 16 + i % 16, y, i / 16, block);
        }
    }
    chunk.light.make_mut().sky.fill(SectionLight::Uniform(15));
    chunk.light.make_mut().block.fill(SectionLight::Uniform(0));
    Saving {
        chunk: Arc::new(chunk),
        held: Held {
            inhabited_time: Some(20),
            ..Held::default()
        },
    }
}

#[test]
fn a_save_allocates_little_for_each_chunk() {
    let dir = tempfile::tempdir().unwrap();
    let storage = AnvilStorage::new(codec());
    let overworld = DimensionType {
        id: DimensionType::OVERWORLD.to_owned(),
        extent: Dimension::OVERWORLD,
        logical_height: 384,
        has_ceiling: false,
        ambient_light: 0.0,
    };
    let path = dir.path().to_str().unwrap();
    storage.open("orewyn:world", path, &overworld).unwrap();
    let chunks: Vec<Saving> = (0..32).map(flat).collect();
    storage.save_shared("orewyn:world", &chunks).unwrap();
    let region = Region::new(ALLOC);
    storage.save_shared("orewyn:world", &chunks).unwrap();
    let change = region.change();
    let allocations = (change.allocations + change.reallocations) / chunks.len();
    let bytes = change.bytes_allocated / chunks.len();
    println!("{allocations} allocations and {bytes} bytes for each chunk");
    assert!(
        allocations <= 200,
        "{allocations} allocations for each chunk"
    );
    assert!(bytes <= 160 * 1024, "{bytes} bytes for each chunk");
}
