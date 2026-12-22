//! The features parity check: the blocks of Loam's decoration against the reference chunks that
//! the vanilla server wrote with its own features (`cargo xtask reference-chunks --set features`).
//! Without a recording the test says so and passes. Chunks whose blocks depend on the load order
//! are skipped and counted. `LOAM_PARITY_DIMENSION` picks one dimension.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::too_many_lines,
    reason = "a test file"
)]

mod parity;

use std::collections::BTreeMap;

use loam_anvil::WorldFolder;
use loam_vanilla_gen::features::FeatureWorld;
use loam_vanilla_gen::stem::Stem;
use parity::{Case, case, vanilla_dir};

fn pairs(v: &serde_json::Value) -> Vec<(i64, i64)> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|p| (p[0].as_i64().unwrap(), p[1].as_i64().unwrap()))
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Default)]
struct Tally {
    chunks: usize,
    skipped: usize,
    wrong_blocks: usize,
    kinds: BTreeMap<(String, String), usize>,
}

fn compare(dir: &std::path::Path, case: &Case, limit: usize, tally: &mut Tally) -> bool {
    let Ok(seeds) = std::fs::read_dir(case.reference.join("features")) else {
        return false;
    };
    let ignore_order = std::env::var_os("LOAM_PARITY_IGNORE_ORDER").is_some();
    let codec = &case.codec;
    for seed_dir in seeds.flatten() {
        let manifest: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(seed_dir.path().join("manifest.json")).unwrap(),
        )
        .unwrap();
        let seed = manifest["seed"].as_i64().unwrap();
        // The block lists exist in newer recordings; heightmaps and ticks flag far more chunks.
        let skip = if manifest.get("order_dependent_blocks").is_some() {
            pairs(&manifest["order_dependent_blocks"])
        } else {
            pairs(&manifest["order_dependent"])
        };
        let mut world = FeatureWorld::for_stem(dir, case.stem, seed).unwrap();
        let mut regions = WorldFolder::new(seed_dir.path())
            .dimension(case.stem.dimension_type, false)
            .unwrap();
        let mut done = 0;
        for target in manifest["targets"].as_array().unwrap() {
            if done >= limit {
                break;
            }
            let (x, z) = (target[0].as_i64().unwrap(), target[1].as_i64().unwrap());
            if !ignore_order && skip.contains(&(x, z)) {
                tally.skipped += 1;
                continue;
            }
            done += 1;
            let nbt = regions.read_nbt(x as i32, z as i32).unwrap().unwrap();
            let want = case.codec.decode(&nbt).unwrap();
            world.generate(x as i32, z as i32).unwrap();
            let mut diffs = Vec::new();
            let extent = case.stem.dimension;
            for y in extent.min_y..extent.min_y + extent.height {
                for lz in 0..16 {
                    for lx in 0..16 {
                        let (bx, bz) = (x as i32 * 16 + lx, z as i32 * 16 + lz);
                        let id = want.block(bx, y, bz).unwrap();
                        let mine = world.state(bx, y, bz);
                        if mine != id {
                            diffs.push((bx, y, bz, mine, id));
                        }
                    }
                }
            }
            for d in &diffs {
                let name = |id: u32| {
                    let b = &codec.registries.blocks;
                    let state = b.state(id).unwrap();
                    let props: Vec<String> = state
                        .properties
                        .iter()
                        .map(|(k, v)| format!("{k}={v}"))
                        .collect();
                    format!("{}[{}]", b.block_name(id).unwrap(), props.join(","))
                };
                let key = (
                    codec.registries.blocks.block_name(d.3).unwrap().to_owned(),
                    codec.registries.blocks.block_name(d.4).unwrap().to_owned(),
                );
                *tally.kinds.entry(key).or_default() += 1;
                if diffs.len() < 6 {
                    eprintln!(
                        "  ({}, {}, {}) mine {} want {}",
                        d.0,
                        d.1,
                        d.2,
                        name(d.3),
                        name(d.4)
                    );
                }
            }
            if !diffs.is_empty() {
                eprintln!(
                    "seed {seed} chunk ({x}, {z}): {} blocks differ",
                    diffs.len()
                );
            }
            tally.wrong_blocks += diffs.len();
            tally.chunks += 1;
            world.retain_near((x as i32, z as i32));
        }
    }
    true
}

#[test]
fn features_match_the_reference_chunks() {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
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
    let only = std::env::var("LOAM_PARITY_DIMENSION").ok();
    let mut tally = Tally::default();
    // ponytail: the Nether's features are not ported yet. Upgrade path: add its stem here.
    for stem in [Stem::OVERWORLD, Stem::END] {
        let case = case(&dir, stem);
        if only.as_deref().is_some_and(|o| o != case.name) {
            continue;
        }
        if !compare(&dir, &case, limit, &mut tally) {
            eprintln!(
                "skipped: no {} features reference (run `cargo xtask reference-chunks --accept-eula --set features --dimension {}`)",
                case.name, case.name
            );
        }
    }
    let mut top: Vec<_> = tally.kinds.into_iter().collect();
    top.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for ((mine, want), n) in top.iter().take(25) {
        eprintln!("{n:7} {mine} (mine) vs {want} (vanilla)");
    }
    eprintln!(
        "{} chunks compared, {} skipped for load order, {} blocks differ",
        tally.chunks, tally.skipped, tally.wrong_blocks
    );
    assert_eq!(tally.wrong_blocks, 0);
}
