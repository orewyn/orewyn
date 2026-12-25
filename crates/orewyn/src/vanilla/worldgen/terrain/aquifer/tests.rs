//! The aquifer against the vanilla server (`reference/AquiferReference.java`).

use crate::vanilla::worldgen::math::java;
use std::path::Path;

use super::{Aquifer, Config, NoiseBasedAquifer, SeaFluidPicker};
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::state::{Anchors, RandomState};
use crate::vanilla::worldgen::terrain::{Block, Cell};
use crate::vanilla::worldgen::volume::Volume;

const REFERENCE: &str = include_str!("../../../../../reference/vanilla/aquifer.txt");

#[test]
// complexity: 21, from before the limit (#1446)
fn aquifer_matches_vanilla() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    assert!(
        dir.exists(),
        "no vanilla data: run `cargo xtask extract-data`"
    );
    let data = WorldgenData::new(&dir);
    let settings = data.read("noise_settings", "overworld").unwrap_or_default();
    let mut checked = 0;
    for line in REFERENCE.lines() {
        let mut fields = line.split(' ');
        let mut next = || {
            fields
                .next()
                .and_then(|f| f.parse::<i64>().ok())
                .unwrap_or(0)
        };
        let (seed, cx, cz) = (next(), java::l2i(next()), java::l2i(next()));
        let want = line.rsplit(' ').next().unwrap_or("");
        let state = RandomState::new(data.clone(), seed, Anchors::OVERWORLD);
        let config = Config::from_json(&state, &settings["aquifers"]).expect("config");
        let volume = Volume::new([16, 384, 16], [cx * 16, -64, cz * 16]);
        let picker = SeaFluidPicker::new(63, Block::new("minecraft:water"));
        let random = state.random_factory("minecraft:aquifer");
        let mut aquifer = Aquifer::Noise(Box::new(NoiseBasedAquifer::new(
            config,
            random,
            &volume,
            Box::new(picker),
        )));
        let mut got = String::new();
        for x in (0..16).step_by(3) {
            for z in (0..16).step_by(3) {
                for y in (0..384).rev().step_by(2) {
                    let (bx, by, bz) = (volume.block_x(x), volume.block_y(y), volume.block_z(z));
                    let density = -0.35
                        + 0.4 * f64::from((bx * 7 + by * 13 + bz * 29).rem_euclid(100)) / 100.0;
                    let code = match aquifer.compute_substance(bx, by, bz, density) {
                        Cell::Solid => 0,
                        Cell::Block(b) if b.is_air() => 1,
                        Cell::Block(b) if b.is("minecraft:water") => 2,
                        Cell::Block(_) => 3,
                    } + if aquifer.should_schedule_fluid_update() {
                        4
                    } else {
                        0
                    };
                    got.push(char::from(b'0' + code));
                }
            }
        }
        assert_eq!(want, got, "{seed} chunk {cx} {cz}");
        checked += got.len();
    }
    assert_eq!(checked, 9 * 6 * 6 * 192);
}
