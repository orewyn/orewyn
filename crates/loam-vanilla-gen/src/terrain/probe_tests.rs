//! The probe against single lookups.

use std::collections::BTreeSet;
use std::path::Path;

use super::TerrainGenerator;

fn terrain(seed: i64) -> TerrainGenerator {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    TerrainGenerator::new(&dir, seed).expect("run `cargo xtask extract-data`")
}

/// Quart columns spread over many biomes.
fn columns(count: i32) -> impl Iterator<Item = (i32, i32)> {
    (0..count).map(|i| (i * 131 - 4000, 3000 - i * 89))
}

#[test]
fn a_probe_answers_as_single_lookups() {
    let terrain = terrain(12_345);
    let mut probe = terrain.biome_probe();
    for (qx, qz) in columns(40) {
        for qy in [-16, -3, 0, 15, 16, 40, 79] {
            let single = terrain.biome_at_quart(qx, qy, qz);
            assert_eq!(**probe.biome(qx, qy, qz), *single, "{qx} {qy} {qz}");
        }
    }
}

#[test]
fn a_column_ruled_out_has_no_such_biome_at_any_height() {
    let terrain = terrain(12_345);
    let sets = [
        vec!["minecraft:desert"],
        vec!["minecraft:plains", "minecraft:savanna", "minecraft:taiga"],
        vec!["minecraft:beach", "minecraft:snowy_beach"],
        vec![
            "minecraft:dark_forest",
            "minecraft:jungle",
            "minecraft:swamp",
        ],
    ];
    let count = if cfg!(debug_assertions) { 60 } else { 400 };
    let (mut ruled_out, mut kept) = (0, 0);
    for names in sets {
        let wanted: BTreeSet<String> = names.iter().map(|n| (*n).to_owned()).collect();
        let filter = terrain.biome_filter(&wanted);
        let accepts = |b: &str| wanted.contains(b);
        for column in columns(count) {
            let mut probe = terrain.biome_probe();
            let somewhere = probe.any_in_column(column, -20..=84, accepts);
            if probe.column_may_hold(&filter, column, -20..=84, accepts) {
                kept += 1;
            } else {
                ruled_out += 1;
                assert!(!somewhere, "{names:?} at {column:?}");
            }
        }
    }
    // It must rule most columns out to be of use, and keep some to be a test.
    assert!(ruled_out > 3 * kept && kept > 0, "{ruled_out} {kept}");
}
