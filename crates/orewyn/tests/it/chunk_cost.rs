//! What a chunk costs after its terrain: light, and the packet that carries it. Measurements,
//! not checks; each prints its figures and `docs/design/performance.md` holds the last ones.
//!
//! The terrain is seed 1 in three places, because the cost depends on it: open ocean, land with
//! hills and caves, and a coast. `OREWYN_CHUNK_DUMP=<directory>` writes the block states of each
//! as `<name>.bin` for `crates/orewyn/reference/vanilla/LightBench.java`, which lights the same
//! chunks with the vanilla engine. `OREWYN_PACKET_DUMP=<directory>` writes the chunk packets
//! before compression for `crates/orewyn/reference/net/DeflateBench.java`, which compresses them
//! as the vanilla server does.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "measurements fail loudly"
)]

use crate::common;

use std::io::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use orewyn::model::lighting::Lighting;
use orewyn::vanilla::light::{LightProps, VanillaLighting};
use orewyn::vanilla::worldgen::provider::VanillaOverworld;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BiomeRegistry, Chunk, ChunkPos, Dimension, Formats, Status, Strategy};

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
        world: "orewyn:world".to_owned(),
        seed: SEED,
        structures: false,
        dimension: "minecraft:overworld".to_owned(),
        preset: orewyn_shared::world::Preset::Normal,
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

fn light_props() -> Arc<LightProps> {
    let report = std::fs::read_to_string(data().join("reports/light.json")).unwrap();
    Arc::new(LightProps::from_report(&report).unwrap())
}

/// The chunks of a terrain that have all their neighbours, each with them.
fn inner(chunks: &[Chunk]) -> Vec<(&Chunk, Vec<NeighbourRef<'_>>)> {
    let all = chunks.iter().map(|c| (c, neighbours(chunks, c)));
    all.filter(|(_, near)| near.len() == 8).collect()
}

/// The best time of `ROUNDS` runs of `work`, for each of `n` chunks.
fn best_of(n: usize, mut work: impl FnMut()) -> Duration {
    let rounds = (0..ROUNDS).map(|_| {
        let started = Instant::now();
        work();
        started.elapsed()
    });
    rounds.min().unwrap() / u32::try_from(n).unwrap()
}

/// Light for each chunk of generated terrain, one core:
/// `cargo test --release -p orewyn --test it chunk_cost::light_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn light_cost() {
    let light = VanillaLighting::new(light_props());
    for (name, x0, z0) in PLACES {
        let chunks = terrain(x0, z0);
        if let Ok(dir) = std::env::var("OREWYN_CHUNK_DUMP") {
            let path = std::path::Path::new(&dir).join(format!("{name}.bin"));
            dump(&chunks, &path);
        }
        let inner = inner(&chunks);
        let best = best_of(inner.len(), || {
            for (c, near) in &inner {
                std::hint::black_box(light.light(&world(), c, near).unwrap());
            }
        });
        let n = inner.len();
        eprintln!("light, {name}: {best:?} for each chunk ({n} chunks, best of {ROUNDS} rounds)");
    }
}

/// The chunk packet of lit terrain, one core: building it, and framing it with compression.
/// `cargo test --release -p orewyn --test it chunk_cost::packet_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn packet_cost() {
    let blocks = common::flat::registry();
    let light = VanillaLighting::new(light_props());
    for (name, x0, z0) in PLACES {
        let terrain = terrain(x0, z0);
        let lit = inner(&terrain).into_iter().map(|(c, near)| {
            let mut c = c.clone();
            c.light = light.light(&world(), &c, &near).unwrap();
            c
        });
        let chunks: Vec<Chunk> = lit.collect();
        let payload = |c: &Chunk| orewyn::edge::chunk_payload(c, Some(&blocks)).unwrap();
        let payloads: Vec<Vec<u8>> = chunks.iter().map(payload).collect();
        if let Ok(dir) = std::env::var("OREWYN_PACKET_DUMP") {
            let path = std::path::Path::new(&dir).join(format!("{name}.packets"));
            let mut out = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
            for p in &payloads {
                let len = u32::try_from(p.len()).unwrap();
                out.write_all(&len.to_be_bytes()).unwrap();
                out.write_all(p).unwrap();
            }
        }
        let frame = |p: &Vec<u8>| orewyn::net::frame::encode(p, Some(256));
        let build = best_of(chunks.len(), || {
            for c in &chunks {
                std::hint::black_box(payload(c));
            }
        });
        let framing = best_of(chunks.len(), || {
            for p in &payloads {
                std::hint::black_box(frame(p));
            }
        });
        let n = payloads.len();
        let bytes = payloads.iter().map(Vec::len).sum::<usize>() / n;
        let framed = payloads.iter().map(|p| frame(p).len()).sum::<usize>() / n;
        eprintln!(
            "packet, {name}: build {build:?}, frame and compress {framing:?}, \
             {bytes} bytes, {framed} on the wire ({n} chunks, best of {ROUNDS} rounds)"
        );
    }
}
