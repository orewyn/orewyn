//! Tests against the vanilla server's noise router (`reference/DensityReference.java`).

use crate::vanilla::worldgen::math::java;
use std::path::Path;

use super::compile;
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::state::{Anchors, RandomState};

const CLIMATE: &str = include_str!("../../../../reference/vanilla/climate.txt");

fn vanilla_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1")
}

#[test]
fn climate_functions_match_vanilla() {
    let dir = vanilla_dir();
    assert!(
        dir.exists(),
        "no vanilla data: run `cargo xtask extract-data`"
    );
    let data = WorldgenData::new(&dir);
    let router = data
        .read("noise_settings", "overworld")
        .map(|v| v["noise_router"].clone());
    let router = router.unwrap_or_default();
    let mut checked = 0;
    for line in CLIMATE.lines() {
        let mut fields = line.split(' ');
        let seed: i64 = fields.next().and_then(|f| f.parse().ok()).unwrap_or(0);
        let name = fields.next().unwrap_or("");
        let state = RandomState::new(data.clone(), seed, Anchors::OVERWORLD);
        let sampler = compile(&state, &router[name]);
        assert!(sampler.is_ok(), "{name}: {:?}", sampler.as_ref().err());
        let Ok(sampler) = sampler else { continue };
        for (i, f) in fields.enumerate() {
            let i = java::count(i);
            let (x, y, z) = (
                i * 53 - 1500 + (i * i) % 17,
                i * 7 - 60,
                2000 - i * 71 + (i * 3) % 11,
            );
            let want = f.parse::<i32>().map_or(0, i32::cast_unsigned);
            let got = sampler.sample_value(x, y, z).to_bits();
            assert_eq!(
                want,
                got,
                "{seed} {name} point {i}: expected {} got {}",
                f32::from_bits(want),
                f32::from_bits(got)
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 3 * 6 * 60);
}
