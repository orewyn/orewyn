//! What a chunk costs after its terrain: light. Measurements, not checks; each prints its
//! figures and `docs/design/performance.md` holds the last ones.
//!
//! The terrain is seed 1 in three places, because the cost depends on it: open ocean, land with
//! hills and caves, and a coast. `LOAM_CHUNK_DUMP=<directory>` writes the block states of each
//! as `<name>.bin` for `crates/loam-light/reference/LightBench.java`, which lights the same
//! chunks with the vanilla engine.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "measurements fail loudly"
)]

mod common;

use std::io::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use loam_light::{LightProps, VanillaLighting};
use loam_vanilla_gen::provider::VanillaOverworld;
use loam_world::provider::{Lighting, NeighbourRef, WorldCtx, WorldGenerator};
use loam_world::{BiomeRegistry, Chunk, ChunkPos, Dimension, Formats, Status, Strategy};

const SEED: i64 = 1;
/// Chunks along each side of the terrain. The chunks on the edge are neighbours only.
const SIDE: i32 = 8;
const ROUNDS: usize = 30;
/// The terrains, by the chunk where each starts.
const PLACES: [(&str, i32, i32); 3] = [("ocean", 0, 0), ("land", 20, 20), ("coast", 150, -20)];

fn data() -> std::path::PathBuf {
    std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1"
    ))
}

fn world() -> WorldCtx {
    WorldCtx {
        world: "loam:world".to_owned(),
        seed: SEED,
    }
}

/// `SIDE` by `SIDE` chunks of seed 1 terrain from the chunk `(x0, z0)`, rows of `z`, then `x`.
fn terrain(x0: i32, z0: i32) -> Vec<Chunk> {
    let blocks = Arc::new(common::flat::registry());
    let mut names: Vec<String> = std::fs::read_dir(data().join("data/minecraft/worldgen/biome"))
        .unwrap()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            Some(format!("minecraft:{}", name.strip_suffix(".json")?))
        })
        .collect();
    names.sort();
    let biomes = BiomeRegistry::new(names);
    let formats = Formats {
        blocks: Strategy::Blocks {
            global_bits: blocks.global_bits(),
        },
        biomes: Strategy::Biomes {
            global_bits: biomes.global_bits(),
        },
    };
    let generator = VanillaOverworld::new(data(), blocks, biomes);
    (0..SIDE)
        .flat_map(|z| {
            (0..SIDE).map(move |x| ChunkPos {
                x: x0 + x,
                z: z0 + z,
            })
        })
        .map(|pos| {
            let empty = Chunk::empty(pos, Dimension::OVERWORLD, formats, 0, 0);
            generator
                .generate(&world(), empty, Status::Carvers, &[])
                .unwrap()
        })
        .collect()
}

fn dump(chunks: &[Chunk], path: &std::path::Path) {
    let mut out = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    out.write_all(&SIDE.to_be_bytes()).unwrap();
    for c in chunks {
        for s in &c.sections {
            for i in 0..4096 {
                out.write_all(&s.blocks.get(i).to_be_bytes()).unwrap();
            }
        }
    }
}

fn neighbours<'a>(chunks: &'a [Chunk], c: &Chunk) -> Vec<NeighbourRef<'a>> {
    chunks
        .iter()
        .filter(|o| (o.pos.x - c.pos.x).abs() <= 1 && (o.pos.z - c.pos.z).abs() <= 1)
        .filter(|o| o.pos != c.pos)
        .map(|o| NeighbourRef {
            dx: i8::try_from(o.pos.x - c.pos.x).unwrap(),
            dz: i8::try_from(o.pos.z - c.pos.z).unwrap(),
            chunk: o,
        })
        .collect()
}

/// Light for each chunk of generated terrain, one core:
/// `cargo test --release -p loam-server --test chunk_cost light_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn light_cost() {
    let props = LightProps::from_report(
        &std::fs::read_to_string(data().join("reports/light.json")).unwrap(),
    )
    .unwrap();
    let light = VanillaLighting::new(Arc::new(props));
    for (name, x0, z0) in PLACES {
        let chunks = terrain(x0, z0);
        if let Ok(dir) = std::env::var("LOAM_CHUNK_DUMP") {
            dump(
                &chunks,
                &std::path::Path::new(&dir).join(format!("{name}.bin")),
            );
        }
        let inner: Vec<(&Chunk, Vec<NeighbourRef<'_>>)> = chunks
            .iter()
            .map(|c| (c, neighbours(&chunks, c)))
            .filter(|(_, near)| near.len() == 8)
            .collect();
        let mut best = Duration::MAX;
        for _ in 0..ROUNDS {
            let started = Instant::now();
            for (c, near) in &inner {
                std::hint::black_box(light.light(&world(), c, near).unwrap());
            }
            best = best.min(started.elapsed());
        }
        let n = u32::try_from(inner.len()).unwrap();
        eprintln!(
            "light, {name}: {:?} for each chunk ({n} chunks, best of {ROUNDS} rounds)",
            best / n
        );
    }
}
