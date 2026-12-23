//! The light parity check: Loam lights the blocks of the reference chunks of the `features`
//! set, and the result is compared with the light that the vanilla server stored with them.
//! Chunks whose stored data depends on the load order are skipped and counted: vanilla keeps
//! the light of before a neighbour wrote a spike into such a chunk. Without a recording the test says so and passes, unless
//! `LOAM_PARITY_REQUIRE` is set. `LOAM_PARITY_DIMENSION` picks one
//! dimension.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    reason = "a test file"
)]

use crate::parity;

use std::sync::Arc;

use loam_vanilla::light::{LightProps, VanillaLighting};
use loam_vanilla::worldgen::stem::Stem;
use loam_world::provider::NeighbourRef;
use loam_world::{Chunk, ChunkLight};
use parity::{Case, case, vanilla_dir};

/// The blocks of `got` whose sky or block light differs from `want`.
fn differences(want: &ChunkLight, got: &ChunkLight) -> usize {
    let layers = [(&want.sky, &got.sky), (&want.block, &got.block)];
    layers
        .iter()
        .flat_map(|(want, got)| want.iter().zip(got.iter()))
        .map(|(want, got)| {
            (0..4096)
                .filter(|i| {
                    let (x, y, z) = (i & 15, i >> 8, (i >> 4) & 15);
                    want.get(x, y, z) != got.get(x, y, z)
                })
                .count()
        })
        .sum()
}

#[derive(Default)]
struct Tally {
    chunks: usize,
    skipped: usize,
    wrong: usize,
}

/// Lights the targets of each recording of `case`.
fn compare(case: &Case, lighting: &VanillaLighting, limit: usize) -> Option<Tally> {
    let seeds = std::fs::read_dir(case.recordings.clone()).ok()?;
    let mut tally = Tally::default();
    for seed_dir in seeds.flatten() {
        let manifest = parity::read_json(&seed_dir.path().join("manifest.json"));
        let mut regions = loam_storage::anvil::WorldFolder::new(seed_dir.path())
            .dimension(case.stem.dimension_type, false)
            .unwrap();
        for target in manifest["targets"].as_array().unwrap().iter().take(limit) {
            let (x, z) = (
                target[0].as_i64().unwrap() as i32,
                target[1].as_i64().unwrap() as i32,
            );
            let dependent = manifest["order_dependent"].as_array();
            if dependent.is_some_and(|d| d.contains(target)) {
                tally.skipped += 1;
                continue;
            }
            let mut read = |dx: i8, dz: i8| -> Option<Chunk> {
                let nbt = regions
                    .read_nbt(x + i32::from(dx), z + i32::from(dz))
                    .unwrap()?;
                (nbt.get("status")?.as_str()? == "minecraft:full")
                    .then(|| case.codec.decode(&nbt).unwrap())
            };
            let middle = read(0, 0).unwrap();
            let around: Vec<(i8, i8, Chunk)> = (-1..=1)
                .flat_map(|dx| (-1..=1).map(move |dz| (dx, dz)))
                .filter(|at| *at != (0, 0))
                .filter_map(|(dx, dz)| Some((dx, dz, read(dx, dz)?)))
                .collect();
            // A target with a neighbour that vanilla did not finish was lit with more blocks
            // than the recording holds.
            if around.len() < 8 {
                continue;
            }
            let neighbours: Vec<NeighbourRef<'_>> = around
                .iter()
                .map(|(dx, dz, chunk)| NeighbourRef {
                    dx: *dx,
                    dz: *dz,
                    chunk,
                })
                .collect();
            let got = lighting.light_chunk(&middle, &neighbours).unwrap();
            let differ = differences(&middle.light, &got);
            if differ > 0 {
                eprintln!("chunk ({x}, {z}): {differ} light values differ");
            }
            tally.chunks += 1;
            tally.wrong += differ;
        }
    }
    Some(tally)
}

#[test]
fn light_matches_the_reference_chunks() {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let props = std::fs::read_to_string(dir.join("reports/light.json")).unwrap();
    let lighting = VanillaLighting::new(Arc::new(LightProps::from_report(&props).unwrap()));
    let limit = if std::env::var_os("LOAM_PARITY_ALL").is_some() {
        usize::MAX
    } else {
        16
    };
    let only = std::env::var("LOAM_PARITY_DIMENSION").ok();
    // ponytail: only the End has been compared. Upgrade path: add the other stems here when
    // their features sets match.
    for stem in [Stem::END] {
        let case = case(&dir, stem, "features");
        if only.as_deref().is_some_and(|o| o != case.name) {
            continue;
        }
        let Some(tally) = compare(&case, &lighting, limit) else {
            case.missing("no recording");
            continue;
        };
        eprintln!(
            "{}: {} chunks lit, {} skipped for load order, {} light values differ",
            case.name, tally.chunks, tally.skipped, tally.wrong
        );
        assert_eq!(tally.wrong, 0);
    }
}
