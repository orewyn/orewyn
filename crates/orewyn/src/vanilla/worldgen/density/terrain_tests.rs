//! Tests of `final_density` and `chunk_surface_level` against the vanilla server
//! (`reference/TerrainReference.java`): points, and volumes through the batch path.

use crate::vanilla::worldgen::math::java;
use std::path::Path;

use super::compile;
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::state::{Anchors, RandomState};
use crate::vanilla::worldgen::volume::Volume;

const TERRAIN: &str = include_str!("../../../../reference/vanilla/terrain.txt");

fn volume_of(name: &str) -> Volume {
    match name {
        "final_density_step1" => Volume::new([6, 12, 6], [37, -9, -50]),
        "final_density_cells" => Volume {
            step_x: 4,
            step_y: 8,
            step_z: 4,
            ..Volume::new([5, 9, 5], [-16, -64, 16])
        },
        _ => Volume::new([16, 1, 16], [16, 0, -32]),
    }
}

#[test]
fn terrain_functions_match_vanilla() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    assert!(
        dir.exists(),
        "no vanilla data: run `cargo xtask extract-data`"
    );
    let data = WorldgenData::new(&dir);
    let router = data
        .read("noise_settings", "overworld")
        .map(|v| v["noise_router"].clone())
        .unwrap_or_default();
    let mut checked = 0;
    for line in TERRAIN.lines() {
        let mut fields = line.split(' ');
        let seed: i64 = fields.next().and_then(|f| f.parse().ok()).unwrap_or(0);
        let kind = fields.next().unwrap_or("");
        let name = fields.next().unwrap_or("");
        let function = name
            .strip_suffix("_step1")
            .or_else(|| name.strip_suffix("_cells"))
            .unwrap_or(name);
        let state = RandomState::new(data.clone(), seed, Anchors::OVERWORLD);
        let sampler = compile(&state, &router[function]).expect("compile");
        let want: Vec<u32> = fields
            .map(|f| f.parse::<i32>().map_or(0, i32::cast_unsigned))
            .collect();
        let got: Vec<u32> = if kind == "point" {
            (0..java::count(want.len()))
                .map(|i| {
                    let (x, y, z) = (
                        i * 53 - 1500 + (i * i) % 17,
                        i * 7 - 60,
                        2000 - i * 71 + (i * 3) % 11,
                    );
                    sampler.sample_value(x, y, z).to_bits()
                })
                .collect()
        } else {
            let volume = volume_of(name);
            let mut out = vec![0.0_f32; volume.size()];
            sampler.sample_volume(&mut out, &volume);
            out.iter().map(|v| v.to_bits()).collect()
        };
        assert_eq!(want.len(), got.len(), "{seed} {kind} {name}");
        for (i, (w, g)) in want.iter().zip(&got).enumerate() {
            assert_eq!(
                w,
                g,
                "{seed} {kind} {name} [{i}]: expected {} got {}",
                f32::from_bits(*w),
                f32::from_bits(*g)
            );
        }
        checked += got.len();
    }
    assert_eq!(checked, 2 * (80 + 432 + 225 + 256));
}
