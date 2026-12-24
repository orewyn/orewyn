//! Tests against the vanilla server's biome search (`reference/BiomeReference.java`).

use crate::vanilla::worldgen::math::java;
use std::path::Path;

use super::{BiomeSource, SearchMemory, TargetPoint, quantize};
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::density::compile;
use crate::vanilla::worldgen::state::{Anchors, RandomState};

const REFERENCE: &str = include_str!("../../../../reference/vanilla/biome.txt");

fn vanilla_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1")
}

fn source() -> Option<BiomeSource> {
    let path = vanilla_dir().join("reports/biome_parameters/overworld.json");
    let text = std::fs::read_to_string(path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    BiomeSource::from_report(&json).ok()
}

fn numbers(fields: &[&str]) -> Vec<i64> {
    fields.iter().filter_map(|f| f.parse().ok()).collect()
}

#[test]
fn nearest_biome_matches_vanilla() {
    let source = source();
    assert!(
        source.is_some(),
        "no biome parameters: run `cargo xtask extract-data`"
    );
    let Some(source) = source else { return };
    let mut memory = SearchMemory::default();
    let mut checked = 0;
    for line in REFERENCE.lines() {
        let fields: Vec<&str> = line.split(' ').collect();
        let (values, biome) = match fields[0] {
            "target" => (numbers(&fields[1..7]), fields[7]),
            _ => (numbers(&fields[5..11]), fields[11]),
        };
        let target = TargetPoint {
            values: [
                values[0], values[1], values[2], values[3], values[4], values[5],
            ],
        };
        assert_eq!(source.find(target, &mut memory), biome, "{line}");
        checked += 1;
    }
    assert_eq!(checked, 3800);
}

#[test]
fn quantize_truncates_toward_zero() {
    assert_eq!(quantize(0.5), 5000);
    assert_eq!(quantize(-0.56789), -5678);
    assert_eq!(quantize(0.000_09), 0);
}

#[test]
fn climate_at_quart_positions_matches_vanilla() {
    let dir = vanilla_dir();
    assert!(
        dir.exists(),
        "no vanilla data: run `cargo xtask extract-data`"
    );
    let data = WorldgenData::new(&dir);
    let router = data
        .read("noise_settings", "overworld")
        .map(|v| v["noise_router"].clone())
        .unwrap_or_default();
    let names = [
        ("temperature", 0),
        ("vegetation", 1),
        ("continents", 2),
        ("erosion", 3),
        ("depth", 4),
        ("ridges", 5),
    ];
    let mut checked = 0;
    for seed in [42_i64, -7] {
        let state = RandomState::new(data.clone(), seed, Anchors::OVERWORLD);
        let samplers: Vec<_> = names
            .iter()
            .filter_map(|(n, i)| compile(&state, &router[*n]).ok().map(|s| (s, *i)))
            .collect();
        assert_eq!(samplers.len(), names.len());
        for line in REFERENCE
            .lines()
            .filter(|l| l.starts_with(&format!("quart {seed} ")))
        {
            let f: Vec<&str> = line.split(' ').collect();
            let q = numbers(&f[2..5]);
            let want = numbers(&f[5..11]);
            for (sampler, index) in &samplers {
                let value = sampler.sample_value(
                    java::l2i(q[0] << 2),
                    java::l2i(q[1] << 2),
                    java::l2i(q[2] << 2),
                );
                let got = TargetPoint::from_floats([value; 6]).values[0];
                assert_eq!(got, want[*index], "{line} parameter {index}");
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 2 * 400 * 6);
}

#[test]
fn biome_temperature_matches_vanilla() {
    use super::BiomeTemperature;
    let dir = vanilla_dir();
    if !dir.exists() {
        eprintln!("data/vanilla/26.4.1 is missing: run `cargo xtask extract-data`");
        return;
    }
    let data = WorldgenData::new(&dir);
    let mut rows = 0;
    for line in include_str!("../../../../reference/vanilla/surface.txt")
        .lines()
        .filter(|l| l.starts_with("temp "))
    {
        let f: Vec<&str> = line.split(' ').collect();
        let temperature = BiomeTemperature::load(&data, f[1]).unwrap();
        let (x, y, z): (i32, i32, i32) = (
            f[2].parse().unwrap(),
            f[3].parse().unwrap(),
            f[4].parse().unwrap(),
        );
        let bits: i32 = f[5].parse().unwrap();
        assert_eq!(
            temperature.at(x, y, z, 63).to_bits().cast_signed(),
            bits,
            "{line}"
        );
        assert_eq!(
            temperature.cold_enough_to_snow(x, y, z, 63).to_string(),
            f[6],
            "{line}"
        );
        rows += 1;
    }
    assert_eq!(rows, 600);
}

#[test]
fn a_hint_never_changes_the_biome() {
    let Some(source) = source() else { return };
    // The previous answer as the hint, over climates that are unrelated to each other.
    let mut hint = SearchMemory::default();
    for line in REFERENCE.lines() {
        let fields: Vec<&str> = line.split(' ').collect();
        let from = if fields[0] == "target" { 1 } else { 5 };
        let values = numbers(&fields[from..from + 6]);
        let target = TargetPoint {
            values: std::array::from_fn(|i| values[i]),
        };
        let fresh = source.find(target, &mut SearchMemory::default());
        assert_eq!(&**source.find_near(target, &mut hint), fresh, "{line}");
    }
}
