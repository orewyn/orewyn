//! The features parity check: the blocks of Loam's decoration in each dimension against the
//! reference chunks that the vanilla server wrote with its own features
//! (`cargo xtask reference-chunks --set features [--dimension nether]`). Without a recording the
//! test says so and passes. Chunks whose blocks depend on the load order are skipped and counted.
//! `LOAM_PARITY_DIMENSION=nether` runs one dimension.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    reason = "a test file"
)]

#[path = "features_parity/baseline.rs"]
mod baseline;
mod parity;

use std::collections::BTreeMap;
use std::path::Path;

use loam_storage::anvil::WorldFolder;
use loam_vanilla::worldgen::features::FeatureWorld;
use loam_vanilla::worldgen::stem::Stem;
use loam_world::ChunkPos;
use parity::{Case, case, read_json, vanilla_dir};

#[derive(Default)]
struct Tally {
    chunks: usize,
    skipped: usize,
    spread: usize,
    blocks: usize,
    /// How often each pair of (generated, recorded) block names differs.
    kinds: BTreeMap<(String, String), usize>,
    unsupported: Vec<String>,
    /// The differing blocks of each compared chunk, as `(seed, x, z, blocks)`.
    per_chunk: Vec<(i64, i64, i64, usize)>,
}

/// The targets of a manifest whose blocks depend on the load order.
fn order_dependent(manifest: &serde_json::Value) -> Vec<serde_json::Value> {
    // The block lists exist in newer recordings; heightmaps and ticks flag far more chunks.
    let list = manifest
        .get("order_dependent_blocks")
        .unwrap_or_else(|| &manifest["order_dependent"]);
    list.as_array().cloned().unwrap_or_default()
}

fn compare_seed(case: &Case, dir: &Path, recording: &Path, limit: usize, tally: &mut Tally) {
    let manifest = read_json(&recording.join("manifest.json"));
    let seed = manifest["seed"].as_i64().unwrap();
    let ignore_order = std::env::var_os("LOAM_PARITY_IGNORE_ORDER").is_some();
    let skip = order_dependent(&manifest);
    let mut world = FeatureWorld::for_stem(dir, case.stem, seed).unwrap();
    let mut regions = WorldFolder::new(recording)
        .dimension(case.stem.dimension_type, false)
        .unwrap();
    let mut done = 0;
    for target in manifest["targets"].as_array().unwrap() {
        if done >= limit {
            break;
        }
        if !ignore_order && skip.contains(target) {
            tally.skipped += 1;
            continue;
        }
        done += 1;
        let x = target[0].as_i64().unwrap() as i32;
        let z = target[1].as_i64().unwrap() as i32;
        let nbt = regions.read_nbt(x, z).unwrap().unwrap();
        let want = case.codec.decode(&nbt).unwrap();
        world.generate(x, z).unwrap();
        let pos = ChunkPos { x, z };
        let (blocks, spread) =
            case.block_differences(&want, pos, |[x, y, z]| Some(world.state(x, y, z)));
        report(case, &want, &world, (seed, x, z), &blocks, tally);
        tally.chunks += 1;
        tally.spread += spread;
        world.retain_near((x, z));
    }
    let library = world.decorator().library();
    let mut unsupported = library.unsupported.lock().unwrap();
    tally.unsupported.extend(std::mem::take(&mut *unsupported));
}

/// Counts the differences of one chunk and prints the first of them.
fn report(
    case: &Case,
    want: &loam_world::Chunk,
    world: &FeatureWorld,
    (seed, cx, cz): (i64, i32, i32),
    blocks: &[[i32; 3]],
    tally: &mut Tally,
) {
    for (i, &[x, y, z]) in blocks.iter().enumerate() {
        let mine = case.name_of(world.state(x, y, z)).to_owned();
        let theirs = case.name_of(want.block(x, y, z).unwrap()).to_owned();
        if i < 4 {
            eprintln!("  ({x}, {y}, {z}) mine {mine} want {theirs}");
        }
        *tally.kinds.entry((mine, theirs)).or_default() += 1;
    }
    if !blocks.is_empty() {
        eprintln!(
            "{} seed {seed} chunk ({cx}, {cz}): {} blocks differ",
            case.name,
            blocks.len()
        );
    }
    tally.blocks += blocks.len();
    tally
        .per_chunk
        .push((seed, cx.into(), cz.into(), blocks.len()));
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
    let Ok(seeds) = std::fs::read_dir(&case.recordings) else {
        eprintln!(
            "skipped: no {name} features reference (run `cargo xtask reference-chunks --accept-eula --set features --dimension {name}`)",
            name = case.name
        );
        return;
    };
    // Generating a chunk and its neighbours is slow in a debug build, so `cargo test` compares
    // the first targets of each seed. `LOAM_PARITY_ALL=1` with `--release` compares them all, and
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
    let mut tally = Tally::default();
    for seed_dir in seeds.flatten() {
        compare_seed(&case, &dir, &seed_dir.path(), limit, &mut tally);
    }
    let mut top: Vec<_> = tally.kinds.into_iter().collect();
    top.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for ((mine, theirs), n) in top.iter().take(25) {
        eprintln!("{n:7} {mine} (mine) vs {theirs} (vanilla)");
    }
    tally.unsupported.sort();
    tally.unsupported.dedup();
    eprintln!(
        "{}: {} chunks compared, {} skipped for load order, {} blocks of block ticks ignored, {} blocks differ; unsupported feature types: {:?}",
        case.name, tally.chunks, tally.skipped, tally.spread, tally.blocks, tally.unsupported
    );
    // The overworld's features are incomplete, so it is held to a ratchet (ADR 0212).
    if case.stem.id == Stem::OVERWORLD.id {
        let mut baseline = baseline::Baseline::load();
        for &(seed, x, z, blocks) in &tally.per_chunk {
            baseline.check(seed, (x, z), blocks);
        }
        baseline.assert();
    } else {
        assert_eq!(tally.blocks, 0);
    }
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
