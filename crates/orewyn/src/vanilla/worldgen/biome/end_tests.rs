//! The End islands and biomes against the vanilla server (`reference/EndReference.java`).

use crate::vanilla::worldgen::math::java;
use std::path::Path;

use super::EndBiomeSource;
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::density::compile;
use crate::vanilla::worldgen::state::{Anchors, RandomState};

const REFERENCE: &str = include_str!("../../../../reference/vanilla/end.txt");

/// The same points as `EndReference.point`.
fn point(i: i32, axis: i32) -> i32 {
    let spread = if axis == 0 { 7919 } else { 4729 };
    let range = if i % 4 == 0 { 1500 } else { 12_001 };
    (i * spread + i * i * 31 + axis * 977) % range - range / 2
}

#[test]
fn end_islands_and_biomes_match_vanilla() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    assert!(
        dir.exists(),
        "no vanilla data: run `cargo xtask extract-data`"
    );
    let data = WorldgenData::new(&dir);
    let settings = data.read("noise_settings", "end").unwrap_or_default();
    let mut lines = 0;
    for line in REFERENCE.lines() {
        let mut fields = line.split(' ');
        let seed: i64 = fields.next().and_then(|f| f.parse().ok()).unwrap_or(0);
        let kind = fields.next().unwrap_or("");
        let state = RandomState::new(data.clone(), seed, Anchors::OVERWORLD);
        let erosion = compile(&state, &settings["noise_router"]["erosion"]);
        assert!(erosion.is_ok(), "{:?}", erosion.as_ref().err());
        let Ok(erosion) = erosion else { continue };
        let source = EndBiomeSource::new(erosion.clone());
        for (i, want) in fields.enumerate() {
            let i = java::count(i);
            let (x, z) = (point(i, 0), point(i, 1));
            if kind == "islands" {
                let got = erosion.sample_value(x, 0, z).to_bits().cast_signed();
                assert_eq!(want.parse::<i32>().ok(), Some(got), "{seed} at {x} {z}");
            } else {
                let got = source.name(x >> 2, 16, z >> 2);
                assert_eq!(got.strip_prefix("minecraft:"), Some(want), "{seed} {x} {z}");
            }
        }
        lines += 1;
    }
    assert_eq!(lines, 6);
}
