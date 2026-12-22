//! The features parity check: the blocks of Loam's decoration against the reference chunks that
//! the vanilla server wrote with its own features (`cargo xtask reference-chunks --set features`).
//! Without a recording the test says so and passes. Chunks whose blocks depend on the load order
//! are skipped and counted. Until features are complete, a chunk fails when it differs by more
//! than `features_parity/baseline.rs` allows.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::too_many_lines,
    reason = "a test file"
)]

#[path = "features_parity/baseline.rs"]
mod baseline;

use std::collections::BTreeMap;
use std::path::PathBuf;

use loam_anvil::{ChunkCodec, Registries, WorldFolder};
use loam_vanilla_gen::features::FeatureWorld;
use loam_world::{BiomeRegistry, BlockRegistry, Dimension};

fn vanilla_dir() -> Option<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let mut versions: Vec<_> = std::fs::read_dir(root).ok()?.flatten().collect();
    versions.sort_by_key(std::fs::DirEntry::file_name);
    versions
        .into_iter()
        .map(|e| e.path())
        .find(|p| p.join("reports/blocks.json").exists())
}

fn codec(dir: &std::path::Path) -> ChunkCodec {
    let report = std::fs::read_to_string(dir.join("reports/blocks.json")).unwrap();
    let mut names: Vec<String> = std::fs::read_dir(dir.join("data/minecraft/worldgen/biome"))
        .unwrap()
        .flatten()
        .filter_map(|e| {
            e.file_name()
                .to_str()?
                .strip_suffix(".json")
                .map(|n| format!("minecraft:{n}"))
        })
        .collect();
    names.sort();
    let info: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("version.json")).unwrap()).unwrap();
    ChunkCodec {
        registries: Registries {
            blocks: BlockRegistry::from_report(&report).unwrap(),
            biomes: BiomeRegistry::new(names),
        },
        dimension: Dimension::OVERWORLD,
        data_version: i32::try_from(info["world_version"].as_i64().unwrap()).unwrap(),
    }
}

fn pairs(v: &serde_json::Value) -> Vec<(i64, i64)> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|p| (p[0].as_i64().unwrap(), p[1].as_i64().unwrap()))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn features_match_the_reference_chunks() {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let features = dir.join("reference/features");
    let Ok(seeds) = std::fs::read_dir(&features) else {
        eprintln!(
            "skipped: no features reference (run `cargo xtask reference-chunks --accept-eula --set features`)"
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
    let ignore_order = std::env::var_os("LOAM_PARITY_IGNORE_ORDER").is_some();
    let codec = codec(&dir);
    let (mut chunks, mut skipped, mut wrong_blocks) = (0, 0, 0);
    let mut baseline = baseline::Baseline::load();
    let mut kinds: BTreeMap<(String, String), usize> = BTreeMap::new();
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
        let mut world = FeatureWorld::new(&dir, seed).unwrap();
        let mut regions = WorldFolder::new(seed_dir.path())
            .dimension("minecraft:overworld", false)
            .unwrap();
        let mut done = 0;
        for target in manifest["targets"].as_array().unwrap() {
            if done >= limit {
                break;
            }
            let (x, z) = (target[0].as_i64().unwrap(), target[1].as_i64().unwrap());
            if !ignore_order && skip.contains(&(x, z)) {
                skipped += 1;
                continue;
            }
            done += 1;
            let nbt = regions.read_nbt(x as i32, z as i32).unwrap().unwrap();
            let want = codec.decode(&nbt).unwrap();
            world.generate(x as i32, z as i32).unwrap();
            let mut diffs = Vec::new();
            for y in -64..320 {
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
                *kinds.entry(key).or_default() += 1;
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
            wrong_blocks += diffs.len();
            baseline.check(seed, (x, z), diffs.len());
            chunks += 1;
            world.retain_near((x as i32, z as i32));
        }
    }
    let mut top: Vec<_> = kinds.into_iter().collect();
    top.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for ((mine, want), n) in top.iter().take(25) {
        eprintln!("{n:7} {mine} (mine) vs {want} (vanilla)");
    }
    eprintln!(
        "{chunks} chunks compared, {skipped} skipped for load order, {wrong_blocks} blocks differ"
    );
    baseline.assert();
}
