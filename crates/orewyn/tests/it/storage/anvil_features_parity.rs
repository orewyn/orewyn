//! The features parity check: the blocks of orewyn's decoration in each dimension against the
//! reference chunks that the vanilla server wrote with its own features
//! (`cargo xtask reference-chunks --set features [--dimension nether]`). The chunks are decorated
//! in the order in which vanilla decorated them, which the recording holds, so no chunk is left
//! out for its load order. Without a recording the test says so and passes, unless
//! `OREWYN_PARITY_REQUIRE` is set. `OREWYN_PARITY_DIMENSION=nether` runs one dimension.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    reason = "a test file"
)]

use crate::storage::parity;
use crate::storage::replay;
use crate::storage::tally;

use std::path::Path;

use orewyn::storage::anvil::WorldFolder;
use orewyn::vanilla::worldgen::features::FeatureWorld;
use orewyn::vanilla::worldgen::stem::Stem;
use orewyn_shared::world::ChunkPos;
use parity::{Case, case, preset_case, read_json, vanilla_dir};
use replay::{Plan, Pos, order, pair};
use tally::Tally;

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
    // The preset is read as a server reads it from a vanilla world.
    let preset = WorldFolder::new(recording)
        .read_preset()
        .unwrap()
        .unwrap_or_default();
    let mut world = FeatureWorld::for_preset(dir, case.stem, seed, &preset).unwrap();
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
    if std::env::var("OREWYN_PARITY_DIMENSION").is_ok_and(|only| only != case.name) {
        return;
    }
    compare_case(&dir, &case);
}

fn check_preset(preset: &str) {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let case = preset_case(&dir, preset, "features");
    for recording in case.recorded_seeds() {
        let seed = read_json(&recording.join("manifest.json"))["seed"]
            .as_i64()
            .unwrap();
        let folder = WorldFolder::new(&recording);
        let preset = folder.read_preset().unwrap().unwrap();
        // The column, not the height: a tree can cover it, and which tree a served chunk has
        // at a border depends on the order of decoration (ADR 0370).
        let column = |spawn: Option<(i32, i32, i32)>| spawn.map(|(x, _, z)| (x, z));
        assert_eq!(
            column(case.spawn(seed, preset)),
            column(folder.read_level_info().unwrap().spawn),
            "the world spawn of seed {seed}"
        );
    }
    compare_case(&dir, &case);
}

fn compare_case(dir: &Path, case: &Case) {
    let seeds = case.recorded_seeds();
    if seeds.is_empty() {
        return;
    }
    // Generating a chunk and its neighbours is slow in a debug build, so `cargo test` compares
    // a few targets of each seed. `OREWYN_PARITY_ALL=1` with `--release` compares them all, and
    // `OREWYN_PARITY_LIMIT=n` picks a count.
    let limit = std::env::var("OREWYN_PARITY_LIMIT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| {
            if std::env::var_os("OREWYN_PARITY_ALL").is_some() {
                usize::MAX
            } else {
                2
            }
        });
    // One thread for each seed: a replay is in order, but the seeds are independent.
    let tallies = std::thread::scope(|scope| {
        let threads: Vec<_> = seeds
            .iter()
            .map(|seed| scope.spawn(|| compare_seed(case, dir, seed, limit)))
            .collect();
        threads
            .into_iter()
            .map(|t| t.join().unwrap())
            .collect::<Vec<_>>()
    });
    tallies
        .into_iter()
        .fold(Tally::default(), Tally::merge)
        .finish(case);
}

/// Vanilla ticks the fluids of a chunk when it promotes it, and a flow breaks leaf litter that
/// generation placed, as it did on seed 424242424242.
#[test]
fn a_flow_over_leaf_litter_is_not_a_generation_difference() {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let case = case(&dir, Stem::OVERWORLD, "features");
    let blocks = &case.codec.registries.blocks;
    let flow = blocks
        .state_id("minecraft:water", &[("level", "1")])
        .unwrap();
    let source = blocks.state_id("minecraft:water", &[]).unwrap();
    let litter = blocks.state_id("minecraft:leaf_litter", &[]).unwrap();
    let mut want = case.empty(0, 0);
    want.set_block(4, 62, 4, source);
    want.set_block(5, 62, 4, flow);
    let got = |at: [i32; 3]| {
        if at == [5, 62, 4] {
            Some(litter)
        } else {
            want.block(at[0], at[1], at[2])
        }
    };
    let found = case.block_differences(&want, ChunkPos { x: 0, z: 0 }, got);
    assert_eq!(found, (Vec::new(), 1));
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

#[test]
fn a_flat_world_matches_the_reference_chunks() {
    check_preset("flat");
    check_preset("flat_features");
}

#[test]
fn a_large_biomes_world_matches_the_reference_chunks() {
    check_preset("large_biomes");
}

#[test]
fn an_amplified_world_matches_the_reference_chunks() {
    check_preset("amplified");
}

#[test]
fn a_single_biome_world_matches_the_reference_chunks() {
    check_preset("single_biome_surface");
}
