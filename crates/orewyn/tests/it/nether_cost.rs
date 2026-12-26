//! The CPU that one Nether chunk costs, for [performance](../../../../docs/design/performance.md):
//! `cargo test --release -p orewyn --test it nether_cost -- --ignored --nocapture`.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use std::sync::Arc;
use std::time::Instant;

use common::vanilla;
use orewyn::model::lighting::Lighting;
use orewyn::vanilla::light::{LightProps, VanillaLighting};
use orewyn::vanilla::worldgen::provider::VanillaGenerator;
use orewyn::vanilla::worldgen::stem::Stem;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{Chunk, ChunkPos, Formats, Strategy};

#[test]
#[ignore = "a measurement, not a check"]
fn nether_chunk_cost() {
    let stem = Stem::NETHER;
    let blocks = Arc::new(common::flat::registry());
    let biomes = vanilla::biomes();
    let formats = Formats {
        blocks: Strategy::Blocks {
            global_bits: blocks.global_bits(),
        },
        biomes: Strategy::Biomes {
            global_bits: biomes.global_bits(),
        },
    };
    let empty = |x, z| Chunk::empty(ChunkPos { x, z }, stem.dimension, formats, 0, 0);
    let generator = VanillaGenerator::for_stem(stem, vanilla::dir(), blocks, biomes);
    let world = WorldCtx {
        structures: false,
        dimension: "minecraft:overworld".to_owned(),
        preset: orewyn_shared::world::Preset::Normal,
        world: "orewyn:world_nether".to_owned(),
        seed: 1,
    };
    let status = generator.plan(&world).last();
    let generate = |x, z| {
        generator
            .generate(&world, empty(x, z), status, &[])
            .unwrap()
    };

    let started = Instant::now();
    generate(100, 100);
    eprintln!(
        "first chunk, with the generator built: {:?}",
        started.elapsed()
    );

    // A block of neighbouring chunks, as a player's view is.
    let started = Instant::now();
    let chunks: Vec<Chunk> = (0..8)
        .flat_map(|x| (0..4).map(move |z| (x, z)))
        .map(|(x, z)| generate(x, z))
        .collect();
    let each = started.elapsed() / u32::try_from(chunks.len()).unwrap();
    eprintln!(
        "to `{}`: {each:?} for each chunk on one core",
        status.name()
    );

    let report = std::fs::read_to_string(vanilla::dir().join("reports/light.json")).unwrap();
    let light = VanillaLighting::new(Arc::new(LightProps::from_report(&report).unwrap()));
    let started = Instant::now();
    let mut lit = 0;
    for c in &chunks {
        let near: Vec<NeighbourRef<'_>> = chunks
            .iter()
            .filter(|o| {
                (o.pos.x - c.pos.x).abs() <= 1 && (o.pos.z - c.pos.z).abs() <= 1 && o.pos != c.pos
            })
            .map(|o| NeighbourRef {
                dx: i8::try_from(o.pos.x - c.pos.x).unwrap(),
                dz: i8::try_from(o.pos.z - c.pos.z).unwrap(),
                chunk: o,
            })
            .collect();
        if near.len() == 8 {
            light.light(&world, c, &near).unwrap();
            lit += 1;
        }
    }
    eprintln!(
        "light: {:?} for each chunk ({lit} chunks)",
        started.elapsed() / lit
    );
}
