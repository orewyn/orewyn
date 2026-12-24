//! `may_find` against the search itself: where it says no, no depth finds a wanted biome.

use crate::vanilla::worldgen::math::java;
use std::collections::BTreeSet;

use super::parameters::{Parameter, ParameterPoint};
use super::{BiomeSource, SearchMemory, TargetPoint};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

fn overworld() -> BiomeSource {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/vanilla/26.4.1/reports/biome_parameters/overworld.json");
    let text = std::fs::read_to_string(path).expect("run `cargo xtask extract-data`");
    BiomeSource::from_report(&serde_json::from_str(&text).expect("json")).expect("source")
}

/// The biomes that some depth from `depths` finds for the other five values of `flat`.
fn found(source: &BiomeSource, flat: [i64; 5], depths: &[i64]) -> BTreeSet<String> {
    let at = |depth: i64| TargetPoint {
        values: [flat[0], flat[1], flat[2], flat[3], depth, flat[4]],
    };
    depths
        .iter()
        .map(|d| source.find(at(*d), &mut SearchMemory::default()).to_owned())
        .collect()
}

/// Counts the columns that `may_find` rules out, and fails if a depth finds a wanted biome
/// in one of them.
fn ruled_out(source: &BiomeSource, wanted: &[&str], columns: usize, depths: &[i64]) -> usize {
    let filter = source.filter(|b| wanted.contains(&b));
    let mut random = LegacyRandom::new(i64::from(java::count(wanted.len())));
    let mut ruled_out = 0;
    for _ in 0..columns {
        let flat = [0; 5].map(|_| i64::from(random.next_int_bounded(24_001)) - 12_000);
        let target = TargetPoint {
            values: [flat[0], flat[1], flat[2], flat[3], 0, flat[4]],
        };
        if source.may_find(&filter, target) {
            continue;
        }
        ruled_out += 1;
        let hit = found(source, flat, depths);
        let hit: Vec<&String> = hit
            .iter()
            .filter(|b| wanted.contains(&b.as_str()))
            .collect();
        assert!(hit.is_empty(), "{wanted:?} at {flat:?}: found {hit:?}");
    }
    ruled_out
}

#[test]
fn a_column_ruled_out_has_no_wanted_biome_at_any_depth() {
    let source = overworld();
    // Every depth that an entry's interval ends at, its neighbours, and a sweep between.
    let mut depths: Vec<i64> = (-25_000..=25_000).step_by(211).collect();
    for end in [0, 2000, 9000, 10_000, 11_000] {
        depths.extend([end - 1, end, end + 1]);
    }
    let sets: [&[&str]; 6] = [
        &["minecraft:desert"],
        &["minecraft:plains", "minecraft:meadow"],
        &["minecraft:badlands", "minecraft:eroded_badlands"],
        &["minecraft:deep_dark"],
        &["minecraft:lush_caves", "minecraft:dripstone_caves"],
        &["minecraft:ocean", "minecraft:deep_ocean", "minecraft:river"],
    ];
    let columns = if cfg!(debug_assertions) { 60 } else { 600 };
    for wanted in sets {
        let ruled_out = ruled_out(&source, wanted, columns, &depths);
        // The surface biomes are ruled out in most columns; the filter is of no use else.
        let surface = !wanted[0].contains("dark") && !wanted[0].contains("caves");
        assert!(
            !surface || ruled_out > columns / 2,
            "{wanted:?}: {ruled_out}"
        );
    }
}

/// A small source where every integer depth is tried, with entries whose depth intervals
/// nest, overlap and touch.
#[test]
fn a_small_source_agrees_at_every_depth() {
    let p = |min: i64, max: i64| Parameter { min, max };
    let entry = |name: &str, x: (i64, i64), depth: (i64, i64)| {
        let space = [
            p(x.0, x.1),
            p(0, 0),
            p(0, 0),
            p(0, 0),
            p(depth.0, depth.1),
            p(0, 0),
            p(0, 0),
        ];
        (name.to_owned(), ParameterPoint { space })
    };
    let source = BiomeSource::new(&[
        entry("a", (-100, 0), (0, 0)),
        entry("b", (0, 100), (0, 0)),
        entry("a", (-100, 0), (50, 50)),
        entry("b", (0, 100), (50, 50)),
        entry("cave", (-30, 30), (10, 40)),
        entry("deep", (-100, 100), (60, 60)),
        entry("wide", (80, 100), (-20, 80)),
    ])
    .expect("source");
    let depths: Vec<i64> = (-120..=120).collect();
    let mut ruled_out = 0;
    for name in ["a", "b", "cave", "deep", "wide"] {
        let filter = source.filter(|b| b == name);
        for x in -140..=140 {
            let target = TargetPoint {
                values: [x, 0, 0, 0, 0, 0],
            };
            if !source.may_find(&filter, target) {
                ruled_out += 1;
                let hit = found(&source, [x, 0, 0, 0, 0], &depths);
                assert!(!hit.contains(name), "{name} at {x}");
            }
        }
    }
    assert!(ruled_out > 200, "{ruled_out}");
}
