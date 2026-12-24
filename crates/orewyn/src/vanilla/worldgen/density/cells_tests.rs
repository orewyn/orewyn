//! The cell path must give the values of the volume path.

use crate::vanilla::worldgen::math::java;
use std::path::Path;

use serde_json::json;

use super::{CellDensity, Density, Sampler, compile};
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::state::{Anchors, RandomState};
use crate::vanilla::worldgen::volume::Volume;

/// Checks every block; returns how many were left without a value.
fn check(sampler: &Sampler, volume: &Volume, sign_only_above_y: i32) -> usize {
    let mut all = vec![0.0; volume.size()];
    sampler.sample_volume(&mut all, volume);
    let cells = CellDensity::sample(sampler, volume, sign_only_above_y, None);
    let mut skipped = 0;
    for x in 0..volume.size_x {
        for z in 0..volume.size_z {
            for (y, found) in cells.column(x, z, volume.size_y) {
                let (want, block_y) = (all[volume.index(x, y, z)], volume.block_y(y));
                let same = match found {
                    Density::Solid => want > 0.0,
                    Density::Value(v) if v.to_bits() == want.to_bits() => continue,
                    Density::Value(v) => {
                        v.to_bits() == (-1.0f32).to_bits()
                            && want <= 0.0
                            && block_y > sign_only_above_y
                    }
                };
                assert!(same, "{x} {block_y} {z}: {found:?}, not {want}");
                skipped += 1;
            }
        }
    }
    skipped
}

fn state() -> RandomState {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    assert!(
        dir.exists(),
        "no vanilla data: run `cargo xtask extract-data`"
    );
    RandomState::new(WorldgenData::new(&dir), 1, Anchors::OVERWORLD)
}

#[test]
fn cells_of_the_shipped_functions_match_the_volume_path() {
    let state = state();
    for name in ["overworld", "nether", "end", "amplified"] {
        let settings = state.data().read("noise_settings", name).expect("settings");
        let sampler = compile(&state, &settings["noise_router"]["final_density"]).expect("compile");
        for (cx, cz) in [(0, 0), (-300, 500)] {
            let chunk = Volume::new([16, 384, 16], [cx * 16, -64, cz * 16]);
            assert!(check(&sampler, &chunk, 80) > chunk.size() / 4, "{name}");
            check(&sampler, &chunk, i32::MAX);
        }
        check(&sampler, &Volume::new([1, 384, 1], [-7, -64, 13]), 80);
    }
}

/// What structures add is added to every block, whatever the bounds would have decided.
#[test]
fn an_addition_reaches_every_block() {
    let state = state();
    let settings = state
        .data()
        .read("noise_settings", "overworld")
        .expect("settings");
    let sampler = compile(&state, &settings["noise_router"]["final_density"]).expect("compile");
    let volume = Volume::new([16, 384, 16], [48, -64, -32]);
    let mut all = vec![0.0; volume.size()];
    sampler.sample_volume(&mut all, &volume);
    let add = |x: i32, y: i32, z: i32| java::i2f(x + y + z) * 1.0e-3;
    let cells = CellDensity::sample(&sampler, &volume, 80, Some(&add));
    for x in 0..volume.size_x {
        for z in 0..volume.size_z {
            for (y, found) in cells.column(x, z, volume.size_y) {
                let at = (volume.block_x(x), volume.block_y(y), volume.block_z(z));
                let want = all[volume.index(x, y, z)] + add(at.0, at.1, at.2);
                assert_eq!(found, Density::Value(want), "{at:?}");
            }
        }
    }
}

/// A data pack may mix cell sizes, and may sample noise outside of any interpolation.
#[test]
fn cells_of_mixed_sizes_match_the_volume_path() {
    let upscale = |x: u8, y: u8, z: u8| {
        let axis = |size| json!({"mode": "interpolate_linear", "cell_size": size});
        json!({"type": "upscale", "input": "minecraft:overworld/sloped_cheese",
            "x": axis(x), "y": axis(y), "z": axis(z)})
    };
    let noise = json!({"type": "noise", "noise": "minecraft:cave_layer",
        "xz_scale": 1.0, "y_scale": 1.0});
    let function = json!({"type": "add",
        "left": {"type": "max", "left": upscale(8, 4, 8), "right": upscale(3, 5, 6)},
        "right": noise});
    let sampler = compile(&state(), &function).expect("compile");
    for volume in [
        Volume::new([16, 64, 16], [32, 32, -48]),
        Volume::new([7, 30, 5], [-3, 41, 11]),
    ] {
        check(&sampler, &volume, 60);
    }
}
