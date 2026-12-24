//! A bound must never be below a value in its box.

use crate::vanilla::worldgen::math::java;
use std::path::Path;

use super::{Bounds, compile};
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::state::{Anchors, RandomState};
use crate::vanilla::worldgen::volume::Volume;

#[test]
fn vein_bounds_hold_and_skip_most_cells() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    assert!(
        dir.exists(),
        "no vanilla data: run `cargo xtask extract-data`"
    );
    let data = WorldgenData::new(&dir);
    let state = RandomState::new(data, 1, Anchors::OVERWORLD);
    let (mut skipped, mut cells) = (0, 0);
    for name in ["copper_density", "iron_density"] {
        let reference = serde_json::Value::from(format!("minecraft:overworld/ore_vein/{name}"));
        let sampler = compile(&state, &reference).expect("compile");
        for (cx, cz) in [(0, 0), (37, -12), (-300, 500), (1000, 1000)] {
            let chunk = Volume::new([16, 384, 16], [cx * 16, -64, cz * 16]);
            let mut all = vec![0.0; chunk.size()];
            sampler.sample_volume(&mut all, &chunk);
            let mut bounds = Bounds::new(sampler.clone(), chunk);
            for (x, y, z) in
                (0..4).flat_map(|x| (0..48).flat_map(move |y| (0..4).map(move |z| (x, y, z))))
            {
                let cell = Volume::new(
                    [4, 8, 4],
                    [chunk.min_x + x * 4, -64 + y * 8, chunk.min_z + z * 4],
                );
                let upper = bounds.upper(&cell);
                let mut values = vec![0.0; cell.size()];
                sampler.sample_volume(&mut values, &cell);
                for (i, value) in values.iter().enumerate() {
                    assert!(*value <= upper, "{name} {cell:?}: {value} above {upper}");
                    let (lx, ly, lz) = (i / 32, i % 8, i / 8 % 4);
                    let whole = chunk.index(
                        java::index(x) * 4 + lx,
                        java::index(y) * 8 + ly,
                        java::index(z) * 4 + lz,
                    );
                    assert_eq!(value.to_bits(), all[whole].to_bits(), "{name} {cell:?}");
                }
                skipped += usize::from(upper <= 0.0);
                cells += 1;
            }
        }
    }
    assert!(skipped * 10 > cells * 8, "skipped {skipped} of {cells}");
}

/// What the fill skips above the terrain: the bounds cost no noise, and still find the sky.
#[test]
fn unsampled_bounds_of_the_final_density_hold_and_find_the_sky() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    assert!(
        dir.exists(),
        "no vanilla data: run `cargo xtask extract-data`"
    );
    let data = WorldgenData::new(&dir);
    let settings = data.read("noise_settings", "overworld").expect("settings");
    let (mut sky, mut layers) = (0, 0);
    for seed in [1, -7_788_990_011] {
        let state = RandomState::new(data.clone(), seed, Anchors::OVERWORLD);
        let sampler = compile(&state, &settings["noise_router"]["final_density"]).expect("compile");
        for (cx, cz) in [(0, 0), (37, -12), (-300, 500), (1000, 1000)] {
            let chunk = Volume::new([16, 384, 16], [cx * 16, -64, cz * 16]);
            let mut all = vec![0.0; chunk.size()];
            sampler.sample_volume(&mut all, &chunk);
            let mut bounds = Bounds::without_noise_samples(sampler.clone(), chunk);
            for layer in 0..48 {
                let cell = Volume::new([16, 8, 16], [chunk.min_x, -64 + layer * 8, chunk.min_z]);
                let upper = bounds.upper(&cell);
                let above = java::index(layer) * 8;
                for (x, z) in (0..16).flat_map(|x| (0..16).map(move |z| (x, z))) {
                    let start = chunk.index(x, above, z);
                    let worst = all[start..start + 8]
                        .iter()
                        .fold(f32::MIN, |m, v| m.max(*v));
                    assert!(worst <= upper, "{seed} {cell:?}: {worst} above {upper}");
                }
                sky += usize::from(upper <= 0.0);
                layers += 1;
            }
            // A volume cut under the sky has the same values as the whole chunk.
            let lower = Volume::new([16, 200, 16], [chunk.min_x, -64, chunk.min_z]);
            let mut part = vec![0.0; lower.size()];
            sampler.sample_volume(&mut part, &lower);
            for (i, value) in part.iter().enumerate() {
                let (x, z, y) = (i / 200 / 16, i / 200 % 16, i % 200);
                assert_eq!(value.to_bits(), all[chunk.index(x, y, z)].to_bits());
            }
        }
    }
    assert!(sky * 3 > layers, "sky in {sky} of {layers} layers");
}
