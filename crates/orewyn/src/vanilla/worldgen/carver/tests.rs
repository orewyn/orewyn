//! Carver output against the vanilla server (`reference/CarverReference.java`).

use super::{Carver, CarverOutput, ChunkPos, set_large_feature_seed};
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::LegacyRandom;
use crate::vanilla::worldgen::state::Anchors;

const REFERENCE: &str = include_str!("../../../../reference/vanilla/carver.txt");

/// Counts and hashes the calls, as the Java program does.
struct Recorder {
    calls: i64,
    hash: i64,
    seen: std::collections::BTreeSet<(i32, i32, i32)>,
}

impl CarverOutput for Recorder {
    fn carve(&mut self, x: i32, y: i32, z: i32) {
        self.hash = self
            .hash
            .wrapping_mul(31)
            .wrapping_add(i64::from(x) * 1_000_003 + i64::from(z) * 4099 + i64::from(y));
        self.calls += 1;
        self.seen.insert((x, y, z));
    }

    fn min_y(&self) -> i32 {
        -63
    }

    fn max_y(&self) -> i32 {
        312
    }
}

fn data() -> Option<WorldgenData> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    dir.exists().then(|| WorldgenData::new(&dir))
}

#[test]
fn carvers_match_the_server() {
    let Some(data) = data() else {
        eprintln!("data/vanilla/26.4.1 is missing: run `cargo xtask extract-data`");
        return;
    };
    let names = ["cave", "cave_extra_underground", "canyon", "nether_cave"];
    let carvers: Vec<Carver> = names
        .iter()
        .map(|n| Carver::load(&data, n).unwrap())
        .collect();
    let mut rows = 0;
    for line in REFERENCE
        .lines()
        .filter(|l| !l.starts_with("sin") && !l.starts_with("cos"))
    {
        let f: Vec<&str> = line.split(' ').collect();
        let seed: i64 = f[0].parse().unwrap();
        let index = names.iter().position(|n| *n == f[1]).unwrap();
        let chunk = ChunkPos {
            x: f[2].parse().unwrap(),
            z: f[3].parse().unwrap(),
        };
        let mut out = Recorder {
            calls: 0,
            hash: 1_125_899_906_842_597,
            seen: std::collections::BTreeSet::default(),
        };
        let mut random = LegacyRandom::new(0);
        let mut started = 0;
        for dx in -8..=8 {
            for dz in -8..=8 {
                let src = ChunkPos {
                    x: chunk.x + dx,
                    z: chunk.z + dz,
                };
                set_large_feature_seed(
                    &mut random,
                    seed + i64::from(java::count(index)),
                    src.x,
                    src.z,
                );
                if carvers[index].is_start_chunk(&mut random) {
                    started += 1;
                    carvers[index].carve(Anchors::OVERWORLD, &mut random, chunk, src, &mut out);
                }
            }
        }
        let got = format!("{started} {} {} {}", out.calls, out.seen.len(), out.hash);
        assert_eq!(got, f[4..].join(" "), "{line}");
        rows += 1;
    }
    assert_eq!(rows, 72);
}

#[test]
fn sine_and_cosine_tables_match_the_server() {
    let hash = |f: fn(f64) -> f32| {
        (0..65536).fold(1_125_899_906_842_597_i64, |h, k| {
            h.wrapping_mul(31).wrapping_add(i64::from(
                f(f64::from(k) / 10_430.378_350_470_453)
                    .to_bits()
                    .cast_signed(),
            ))
        })
    };
    for line in REFERENCE.lines().take(2) {
        let (name, value) = line.split_once(' ').unwrap();
        let got = if name == "sin" {
            hash(crate::vanilla::worldgen::math::sin)
        } else {
            hash(crate::vanilla::worldgen::math::cos)
        };
        assert_eq!(got.to_string(), value, "{name}");
    }
}
