//! The provider against the terrain generator it wraps.

use crate::worldgen::math::java;
use std::path::PathBuf;
use std::sync::Arc;

use orewyn_world::provider::{WorldCtx, WorldGenerator};
use orewyn_world::{
    BiomeRegistry, BlockRegistry, Chunk, ChunkPos, Dimension, Formats, HeightmapKind, Status,
    Strategy,
};

use super::VanillaGenerator;
use crate::worldgen::stem::Stem;

mod features;
mod order;
mod reference;

fn setup() -> Option<(VanillaGenerator, Arc<BlockRegistry>, BiomeRegistry)> {
    setup_stem(Stem::OVERWORLD)
}

fn setup_stem(stem: Stem) -> Option<(VanillaGenerator, Arc<BlockRegistry>, BiomeRegistry)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    let report = std::fs::read_to_string(dir.join("reports/blocks.json")).ok()?;
    let blocks = Arc::new(BlockRegistry::from_report(&report).ok()?);
    let mut names: Vec<String> = std::fs::read_dir(dir.join("data/minecraft/worldgen/biome"))
        .ok()?
        .flatten()
        .filter_map(|e| {
            Some(format!(
                "minecraft:{}",
                e.file_name().to_str()?.strip_suffix(".json")?
            ))
        })
        .collect();
    names.sort();
    let biomes = BiomeRegistry::new(names);
    Some((
        VanillaGenerator::for_stem(stem, dir, Arc::clone(&blocks), biomes.clone()),
        blocks,
        biomes,
    ))
}

fn empty(blocks: &BlockRegistry, biomes: &BiomeRegistry, x: i32, z: i32) -> Chunk {
    empty_in(Dimension::OVERWORLD, blocks, biomes, x, z)
}

fn empty_in(
    dimension: Dimension,
    blocks: &BlockRegistry,
    biomes: &BiomeRegistry,
    x: i32,
    z: i32,
) -> Chunk {
    let formats = Formats {
        blocks: Strategy::Blocks {
            global_bits: blocks.global_bits(),
        },
        biomes: Strategy::Biomes {
            global_bits: biomes.global_bits(),
        },
    };
    Chunk::empty(ChunkPos { x, z }, dimension, formats, 0, 0)
}

#[test]
fn a_chunk_has_bedrock_stone_a_surface_and_heightmaps() {
    let Some((g, blocks, biomes)) = setup() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let world = WorldCtx {
        world: "minecraft:overworld".into(),
        seed: 1,
        structures: true,
    };
    let chunk = g
        .generate(&world, empty(&blocks, &biomes, 3, -2), Status::Carvers, &[])
        .unwrap();
    assert_eq!(chunk.status, Status::Carvers);
    let name = |y| {
        blocks
            .block_name(chunk.block(50, y, -30).unwrap())
            .unwrap()
            .to_owned()
    };
    assert_eq!(name(-64), "minecraft:bedrock");
    assert_eq!(name(-30), "minecraft:deepslate");
    let top = chunk
        .heightmaps
        .get(HeightmapKind::WorldSurface, 2, 2)
        .unwrap();
    assert!((100..=200).contains(&top) || top > 0, "surface at {top}");
    let surface = i32::from(top) - 64 - 1;
    assert_ne!(name_at(&chunk, &blocks, 50, surface, -30), "minecraft:air");
    assert_eq!(
        name_at(&chunk, &blocks, 50, surface + 1, -30),
        "minecraft:air"
    );
    assert!(chunk.biome(50, 70, -30).is_some());
    let again = g
        .generate(&world, empty(&blocks, &biomes, 3, -2), Status::Carvers, &[])
        .unwrap();
    assert_eq!(
        chunk.sections, again.sections,
        "generation is deterministic"
    );
}

fn name_at(c: &Chunk, blocks: &BlockRegistry, x: i32, y: i32, z: i32) -> String {
    blocks
        .block_name(c.block(x, y, z).unwrap())
        .unwrap()
        .to_owned()
}

#[test]
fn the_spawn_stands_on_dry_ground() {
    let Some((g, blocks, biomes)) = setup() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let world = WorldCtx {
        world: "minecraft:overworld".into(),
        seed: 1,
        structures: true,
    };
    let (x, y, z) = g.spawn(&world).expect("a spawn");
    let chunk = g
        .generate(
            &world,
            empty(&blocks, &biomes, x >> 4, z >> 4),
            Status::Features,
            &[],
        )
        .unwrap();
    assert_eq!(name_at(&chunk, &blocks, x, y, z), "minecraft:air");
    assert_ne!(name_at(&chunk, &blocks, x, y - 1, z), "minecraft:air");
    assert_ne!(name_at(&chunk, &blocks, x, y - 1, z), "minecraft:water");
}

#[test]
fn a_nether_chunk_has_bedrock_twice_a_lava_sea_and_a_spawn_under_the_roof() {
    let Some((g, blocks, biomes)) = setup_stem(Stem::NETHER) else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let world = WorldCtx {
        structures: true,
        world: "orewyn:nether".into(),
        seed: 1,
    };
    assert_eq!(
        g.dimension_types(&world),
        Ok(vec!["minecraft:the_nether".to_owned()])
    );
    let generate = |x, z| {
        let chunk = empty_in(Dimension::NETHER, &blocks, &biomes, x, z);
        g.generate(&world, chunk, Status::Carvers, &[]).unwrap()
    };
    let chunk = generate(0, 0);
    let mut lava = false;
    for x in 0..16 {
        for z in 0..16 {
            assert_eq!(name_at(&chunk, &blocks, x, 0, z), "minecraft:bedrock");
            assert_eq!(name_at(&chunk, &blocks, x, 127, z), "minecraft:bedrock");
            assert_eq!(name_at(&chunk, &blocks, x, 128, z), "minecraft:air");
            lava |= (0..32).any(|y| name_at(&chunk, &blocks, x, y, z) == "minecraft:lava");
        }
    }
    assert!(lava, "the sea below y 32");
    let (x, y, z) = g.spawn(&world).expect("a spawn");
    assert!(y < 127, "under the roof, not on it");
    let chunk = generate(x >> 4, z >> 4);
    assert_eq!(name_at(&chunk, &blocks, x, y, z), "minecraft:air");
    assert_eq!(name_at(&chunk, &blocks, x, y + 1, z), "minecraft:air");
    assert_ne!(name_at(&chunk, &blocks, x, y - 1, z), "minecraft:air");
    assert_ne!(name_at(&chunk, &blocks, x, y - 1, z), "minecraft:lava");
}

/// CPU for each chunk of the provider, one core and then all cores:
/// `cargo test --release -p orewyn-vanilla chunk_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn chunk_cost() {
    use std::time::Instant;
    let Some((g, blocks, biomes)) = setup() else {
        return;
    };
    let g = Arc::new(g);
    let world = WorldCtx {
        world: "minecraft:overworld".into(),
        seed: 1,
        structures: true,
    };
    // A block of neighbouring chunks, as a player's view is.
    let positions: Vec<(i32, i32)> = (0..8)
        .flat_map(|x| (0..4).map(move |z| (x - 4, z - 2)))
        .collect();
    // The first chunk of a worker builds its generator; time it apart.
    let started = Instant::now();
    g.generate(
        &world,
        empty(&blocks, &biomes, 100, 100),
        Status::Carvers,
        &[],
    )
    .unwrap();
    eprintln!(
        "first chunk of a worker, with the generator built: {:?}",
        started.elapsed()
    );
    let started = Instant::now();
    for &(x, z) in &positions {
        g.generate(&world, empty(&blocks, &biomes, x, z), Status::Carvers, &[])
            .unwrap();
    }
    let one = started.elapsed() / u32::try_from(positions.len()).unwrap();
    eprintln!(
        "one core: {one:?} for each chunk ({} chunks)",
        positions.len()
    );
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    let started = Instant::now();
    std::thread::scope(|s| {
        for w in 0..workers {
            let (g, world, blocks, biomes, positions) = (&g, &world, &blocks, &biomes, &positions);
            s.spawn(move || {
                for &(x, z) in positions {
                    g.generate(
                        world,
                        empty(blocks, biomes, x + 200 * (java::count(w) + 1), z),
                        Status::Carvers,
                        &[],
                    )
                    .unwrap();
                }
            });
        }
    });
    let total = started.elapsed();
    let chunks = u32::try_from(positions.len() * workers).unwrap();
    eprintln!(
        "{workers} workers: {:?} wall for each chunk, {:?} of one worker per chunk",
        total / chunks,
        total / u32::try_from(positions.len()).unwrap()
    );
}
