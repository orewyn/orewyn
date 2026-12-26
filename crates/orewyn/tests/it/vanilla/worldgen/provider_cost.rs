//! The cost gate of the provider's own step: what `vanilla:overworld` allocates for a chunk
//! on top of the terrain, which is the conversion to the chunk model and the heightmaps.
//! Allocations do not depend on the load of the machine. The time is printed only.
//! When a change lowers a figure, lower its budget.
//!
//! One test only: the counting allocator counts every thread of the test binary.

use std::alloc::System;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use orewyn::vanilla::worldgen::provider::VanillaOverworld;
use orewyn::vanilla::worldgen::terrain::TerrainGenerator;
use orewyn_shared::world::provider::{WorldCtx, WorldGenerator};
use orewyn_shared::world::{
    BiomeRegistry, BlockRegistry, Chunk, ChunkPos, Dimension, Formats, Status, Strategy,
};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

/// Allocations for one chunk, above those of the terrain.
const ALLOCATIONS: usize = 160;
/// Bytes allocated for one chunk, freed or not, above those of the terrain.
const BYTES: usize = 650_000;

const POSITIONS: [(i32, i32); 4] = [(0, 0), (1, 0), (0, 1), (1, 1)];

fn registries(dir: &Path) -> Option<(Arc<BlockRegistry>, BiomeRegistry)> {
    let report = std::fs::read_to_string(dir.join("reports/blocks.json")).ok()?;
    let blocks = Arc::new(BlockRegistry::from_report(&report).ok()?);
    let mut names: Vec<String> = std::fs::read_dir(dir.join("data/minecraft/worldgen/biome"))
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name();
            Some(format!(
                "minecraft:{}",
                name.to_str()?.strip_suffix(".json")?
            ))
        })
        .collect();
    names.sort();
    Some((blocks, BiomeRegistry::new(names)))
}

#[test]
fn the_conversion_of_a_chunk_stays_within_its_allocation_budget() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    let Some((blocks, biomes)) = registries(&dir) else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let terrain = TerrainGenerator::new(&dir, 1);
    assert!(terrain.is_ok(), "the generator builds from the data");
    let Ok(terrain) = terrain else { return };
    let provider = VanillaOverworld::new(dir, Arc::clone(&blocks), biomes.clone());
    let world = WorldCtx {
        world: "minecraft:overworld".into(),
        seed: 1,
        structures: false,
        dimension: "minecraft:overworld".to_owned(),
        preset: orewyn_shared::world::Preset::Normal,
    };
    let formats = Formats {
        blocks: Strategy::Blocks {
            global_bits: blocks.global_bits(),
        },
        biomes: Strategy::Biomes {
            global_bits: biomes.global_bits(),
        },
    };
    let empty = |x, z| Chunk::empty(ChunkPos { x, z }, Dimension::OVERWORLD, formats, 0, 0);
    // The first round fills the caches of both generators, so that the second round of each
    // does the same terrain work.
    for (x, z) in POSITIONS {
        assert!(terrain.generate_with_biomes(x, z).is_ok());
        assert!(
            provider
                .generate(&world, empty(x, z), Status::Carvers, &[])
                .is_ok()
        );
    }
    let region = Region::new(ALLOC);
    for (x, z) in POSITIONS {
        assert!(terrain.generate_with_biomes(x, z).is_ok());
    }
    let below = region.change();
    let chunks: Vec<Chunk> = POSITIONS.iter().map(|(x, z)| empty(*x, *z)).collect();
    let region = Region::new(ALLOC);
    let started = Instant::now();
    for chunk in chunks {
        assert!(
            provider
                .generate(&world, chunk, Status::Carvers, &[])
                .is_ok()
        );
    }
    let time = started.elapsed() / 4;
    let all = region.change();
    let allocations = all.allocations.saturating_sub(below.allocations) / 4;
    let bytes = all.bytes_allocated.saturating_sub(below.bytes_allocated) / 4;
    eprintln!(
        "for each chunk, above the terrain: {allocations} allocations, {bytes} bytes; \
         {time:?} with the terrain"
    );
    assert!(allocations <= ALLOCATIONS, "{allocations} allocations");
    assert!(bytes <= BYTES, "{bytes} bytes");
}
