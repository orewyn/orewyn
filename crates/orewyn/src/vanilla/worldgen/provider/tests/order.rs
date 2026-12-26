//! The served world decorates each chunk once, in one order, on any number of workers.

use crate::vanilla::worldgen::math::java;
use std::collections::BTreeSet;

use orewyn_shared::world::provider::{WorldCtx, WorldGenerator};
use orewyn_shared::world::{BiomeRegistry, BlockRegistry, Chunk, Status};

use super::super::VanillaGenerator;
use super::super::order::{before, writers};
use super::{empty, setup};
use crate::vanilla::worldgen::features::FeatureWorld;

/// A forest, with trees that reach across chunk borders.
const SEED: i64 = 12345;
const SERVED: [(i32, i32); 4] = [(5, -3), (6, -3), (5, -2), (6, -2)];

fn world() -> WorldCtx {
    WorldCtx {
        world: "minecraft:overworld".into(),
        seed: SEED,
        structures: false,
        dimension: "minecraft:overworld".to_owned(),
        preset: orewyn_shared::world::Preset::Normal,
    }
}

fn serve(
    g: &VanillaGenerator,
    blocks: &BlockRegistry,
    biomes: &BiomeRegistry,
    (x, z): (i32, i32),
) -> Chunk {
    g.generate(&world(), empty(blocks, biomes, x, z), Status::Features, &[])
        .unwrap()
}

/// Every chunk whose decoration the served chunks depend on.
fn needed() -> BTreeSet<(i32, i32)> {
    let mut seen = BTreeSet::new();
    let mut open: Vec<(i32, i32)> = SERVED.into_iter().flat_map(writers).collect();
    while let Some(next) = open.pop() {
        if seen.insert(next) {
            open.extend(before(next));
        }
    }
    seen
}

/// Sorts `chunks` into the served order: a chunk after every chunk in `before` of it.
fn in_order(mut chunks: BTreeSet<(i32, i32)>) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    while !chunks.is_empty() {
        let ready: Vec<(i32, i32)> = chunks
            .iter()
            .filter(|c| before(**c).iter().all(|b| !chunks.contains(b)))
            .copied()
            .collect();
        assert!(!ready.is_empty(), "the order has a cycle");
        for c in ready {
            chunks.remove(&c);
            out.push(c);
        }
    }
    out
}

/// The served chunks are those of one world that decorates each chunk once, in order, so both
/// sides of every chunk border agree.
#[test]
fn a_served_chunk_is_that_of_one_world_decorated_in_order() {
    let Some((g, blocks, biomes)) = setup() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    let mut whole = FeatureWorld::new(&dir, SEED).unwrap();
    for (x, z) in in_order(needed()) {
        whole.decorate_chunk(x, z).unwrap();
    }
    for (cx, cz) in SERVED {
        let chunk = serve(&g, &blocks, &biomes, (cx, cz));
        let differ = (-64..320)
            .flat_map(|y| (0..256).map(move |i| (cx * 16 + i % 16, y, cz * 16 + i / 16)))
            .filter(|(x, y, z)| chunk.block(*x, *y, *z) != Some(whole.state(*x, *y, *z)))
            .count();
        assert_eq!(differ, 0, "blocks of chunk {cx} {cz}");
    }
}

#[test]
fn workers_get_the_same_chunks_and_decorate_each_once() {
    let Some((g, blocks, biomes)) = setup() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let (alone, ..) = setup().unwrap();
    let serial: Vec<Chunk> = SERVED
        .iter()
        .map(|pos| serve(&alone, &blocks, &biomes, *pos))
        .collect();
    let together: Vec<Chunk> = std::thread::scope(|scope| {
        // Two workers for each chunk, last chunk first.
        let workers: Vec<_> = (0..8)
            .map(|i| {
                let (g, blocks, biomes) = (&g, &blocks, &biomes);
                scope.spawn(move || serve(g, blocks, biomes, SERVED[3 - i % 4]))
            })
            .collect();
        workers.into_iter().map(|w| w.join().unwrap()).collect()
    });
    for (i, chunk) in together.iter().enumerate() {
        let expected = &serial[3 - i % 4];
        assert_eq!(chunk.sections, expected.sections);
        assert_eq!(chunk.heightmaps, expected.heightmaps);
    }
    let once = u64::try_from(needed().len()).unwrap();
    assert_eq!(g.decorations_made(), once);
    assert_eq!(alone.decorations_made(), once);
}

/// What an area of decorated chunks costs for each chunk, on one worker and on all cores:
/// `cargo test --release -p orewyn-vanilla features_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn features_cost() {
    const SIDE: i32 = 16;
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    for workers in [1, cores] {
        let Some((g, blocks, biomes)) = setup() else {
            return;
        };
        // The first chunk builds the worker's generator, and needs the most decorations.
        let started = std::time::Instant::now();
        serve(&g, &blocks, &biomes, (0, 0));
        let first = (started.elapsed(), g.decorations_made());
        let started = std::time::Instant::now();
        std::thread::scope(|scope| {
            for w in 0..workers {
                let (g, blocks, biomes) = (&g, &blocks, &biomes);
                scope.spawn(move || {
                    let all = (0..SIDE).flat_map(|x| (0..SIDE).map(move |z| (x, z)));
                    for pos in all.skip(w).step_by(workers) {
                        serve(g, blocks, biomes, pos);
                    }
                });
            }
        });
        let chunks = u32::try_from(SIDE * SIDE).unwrap();
        eprintln!(
            "{workers} workers: first chunk {:?} with {} decorations; {SIDE} by {SIDE} chunks: \
             {:?} of wall time and {:.2} decorations for each",
            first.0,
            first.1,
            started.elapsed() / chunks,
            java::l2d((g.decorations_made() - first.1).cast_signed()) / f64::from(chunks),
        );
    }
}
