//! Spawn search against the vanilla server (`reference/SpawnReference.java`).

use super::{
    HeightmapKind, SpawnColumns, find_spawn_position, parse_spawn_targets, spawn_pos_in_chunk,
    spiral_chunk_offsets,
};
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::state::{Anchors, RandomState};

const REFERENCE: &str = include_str!("../../../../reference/vanilla/spawn.txt");

#[test]
fn spawn_search_matches_the_server() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.exists() {
        eprintln!("data/vanilla/26.4.1 is missing: run `cargo xtask extract-data`");
        return;
    }
    let data = WorldgenData::new(&dir);
    let settings = data.read("noise_settings", "overworld").unwrap();
    let mut rows = 0;
    for line in REFERENCE.lines() {
        let f: Vec<i64> = line.split(' ').map(|v| v.parse().unwrap()).collect();
        let state = RandomState::new(data.clone(), f[0], Anchors::OVERWORLD);
        let targets = parse_spawn_targets(&state, &settings["spawn_target"]).unwrap();
        assert_eq!(
            find_spawn_position(&targets),
            (java::l2i(f[1]), java::l2i(f[2])),
            "{line}"
        );
        rows += 1;
    }
    assert!(rows >= 6);
}

#[test]
fn spiral_starts_at_the_origin_and_covers_the_square() {
    let offsets = spiral_chunk_offsets();
    assert_eq!(offsets[..4], [(0, 0), (1, 0), (1, 1), (0, 1)]);
    assert_eq!(offsets.len(), 121);
    let mut sorted = offsets;
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), 121);
}

/// Flat ground at Y 64, and a lake in the columns with x below 3.
struct Flat;

impl SpawnColumns for Flat {
    fn min_y(&self) -> i32 {
        -64
    }
    fn height(&self, kind: HeightmapKind, x: i32, _: i32) -> i32 {
        match (x < 3, kind) {
            (true, HeightmapKind::OceanFloor) => 60,
            (true, _) => 63,
            (false, _) => 65,
        }
    }
    fn has_fluid(&self, _: i32, _: i32, _: i32) -> bool {
        false
    }
    fn top_face_full(&self, _: i32, y: i32, _: i32) -> bool {
        y <= 64
    }
}

#[test]
fn spawn_in_chunk_skips_water_columns_and_stands_on_the_first_full_block() {
    assert_eq!(spawn_pos_in_chunk(&Flat, 0, 0), Some((3, 65, 0)));
}
