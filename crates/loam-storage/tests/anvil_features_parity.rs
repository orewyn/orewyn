//! The features parity check: the blocks of Loam's decoration in each dimension against the
//! reference chunks that the vanilla server wrote with its own features
//! (`cargo xtask reference-chunks --set features [--dimension nether]`). The chunks are decorated
//! in the order in which vanilla decorated them, which the recording holds, so no chunk is left
//! out for its load order. Without a recording the test says so and passes, unless
//! `LOAM_PARITY_REQUIRE` is set. `LOAM_PARITY_DIMENSION=nether` runs one dimension.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    reason = "a test file"
)]

#[path = "features_parity/baseline.rs"]
mod baseline;
mod parity;
#[path = "features_parity/replay.rs"]
mod replay;
#[path = "features_parity/tally.rs"]
mod tally;

use std::path::Path;

use loam_storage::anvil::WorldFolder;
use loam_vanilla::worldgen::features::FeatureWorld;
use loam_vanilla::worldgen::stem::Stem;
use loam_world::ChunkPos;
use parity::{Case, case, read_json, vanilla_dir};
use replay::{Plan, Pos};
use tally::Tally;

fn pair(value: &serde_json::Value) -> Pos {
    let at = |i: usize| value[i].as_i64().unwrap() as i32;
    (at(0), at(1))
}

/// The chunks of `dimension` in the order in which vanilla decorated them.
fn order(file: &str, dimension: &str) -> Vec<Pos> {
    file.lines()
        .filter_map(|line| {
            let mut words = line.split(' ');
            (words.next()? == dimension).then(|| {
                let mut number = || words.next().unwrap().parse().unwrap();
                (number(), number())
            })
        })
        .collect()
}

/// The first `limit` targets to compare. Those far from spawn come first: they were loaded one
/// at a time, so their replay is nine decorations.
fn targets(manifest: &serde_json::Value, limit: usize) -> Vec<Pos> {
    let spawn = pair(&manifest["spawn_chunk"]);
    let mut all: Vec<Pos> = manifest["targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(pair)
        .collect();
    all.sort_by_key(|p| ((p.0 - spawn.0).abs().max((p.1 - spawn.1).abs()) <= 32, *p));
    all.truncate(limit);
    all
}

fn compare_seed(case: &Case, dir: &Path, recording: &Path, limit: usize) -> Tally {
    let mut tally = Tally::default();
    let manifest = read_json(&recording.join("manifest.json"));
    let seed = manifest["seed"].as_i64().unwrap();
    let Ok(file) = std::fs::read_to_string(recording.join("order.txt")) else {
        case.missing("the recording has no order.txt: it is older than the replay");
        return tally;
    };
    let order = order(&file, case.stem.dimension_type);
    let plan = Plan::new(&order, &targets(&manifest, limit));
    let mut world = FeatureWorld::for_stem(dir, case.stem, seed).unwrap();
    let mut regions = WorldFolder::new(recording)
        .dimension(case.stem.dimension_type, false)
        .unwrap();
    plan.run(&mut world, |world, (x, z)| {
        let nbt = regions.read_nbt(x, z).unwrap().unwrap();
        let want = case.codec.decode(&nbt).unwrap();
        let (blocks, spread) = case.block_differences(&want, ChunkPos { x, z }, |[x, y, z]| {
            Some(world.state(x, y, z))
        });
        tally.add(case, &want, world, (seed, x, z), &blocks);
        tally.spread += spread;
    });
    let unsupported = world.decorator().library().unsupported.lock().unwrap();
    tally.unsupported.extend(unsupported.iter().cloned());
    tally
}

fn check(stem: Stem) {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let case = case(&dir, stem, "features");
    if std::env::var("LOAM_PARITY_DIMENSION").is_ok_and(|only| only != case.name) {
        return;
    }
    let seeds = case.recorded_seeds();
    if seeds.is_empty() {
        return;
    }
    // Generating a chunk and its neighbours is slow in a debug build, so `cargo test` compares
    // a few targets of each seed. `LOAM_PARITY_ALL=1` with `--release` compares them all, and
    // `LOAM_PARITY_LIMIT=n` picks a count.
    let limit = std::env::var("LOAM_PARITY_LIMIT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| {
            if std::env::var_os("LOAM_PARITY_ALL").is_some() {
                usize::MAX
            } else {
                2
            }
        });
    // One thread for each seed: a replay is in order, but the seeds are independent.
    let tallies = std::thread::scope(|scope| {
        let threads: Vec<_> = seeds
            .iter()
            .map(|seed| scope.spawn(|| compare_seed(&case, &dir, seed, limit)))
            .collect();
        threads
            .into_iter()
            .map(|t| t.join().unwrap())
            .collect::<Vec<_>>()
    });
    tallies
        .into_iter()
        .fold(Tally::default(), Tally::merge)
        .finish(&case);
}

#[test]
fn overworld_features_match_the_reference_chunks() {
    check(Stem::OVERWORLD);
}

#[test]
fn nether_features_match_the_reference_chunks() {
    check(Stem::NETHER);
}

#[test]
fn end_features_match_the_reference_chunks() {
    check(Stem::END);
}
