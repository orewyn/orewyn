//! Tests against values from the vanilla server's classes (`reference/NoiseReference.java`).

use super::{Noise, NormalNoise, Normalization, PerlinNoise};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource, XoroshiroRandom};

const REFERENCE: &str = include_str!("../../../../reference/vanilla/noise.txt");

fn rnd<R: RandomSource>(make: impl Fn(i64) -> R, seed: i64) -> R {
    make(seed)
}

/// The values of one reference line, as float bits.
fn expected(name: &str) -> Vec<u32> {
    let prefix = format!("{name} ");
    let line = REFERENCE.lines().find_map(|l| l.strip_prefix(&prefix));
    line.unwrap_or("")
        .split(' ')
        .filter(|f| *f != "|")
        .filter_map(|f| f.parse::<i32>().ok())
        .map(i32::cast_unsigned)
        .collect()
}

/// The same values from a noise: 40 points, 10 plane points and 4 far points.
fn actual(n: &dyn Noise) -> Vec<u32> {
    let mut out = Vec::new();
    for i in 0..40 {
        let i = f64::from(i);
        out.push(
            n.get3(i * 13.37 - 200.0, i * -7.11 + 30.5, i * 5.9 - 77.25)
                .to_bits(),
        );
    }
    for i in 0..10 {
        let i = f64::from(i);
        out.push(n.get2(i * 31.3 - 100.0, i * -17.7 + 5.5).to_bits());
    }
    for p in [
        [3.4e7, 5.0, -3.4e7],
        [1.0e9, -2.5, 7.0e8],
        [-16_777_216.0, 0.0, 16_777_215.9],
        [0.0; 3],
    ] {
        out.push(n.get3(p[0], p[1], p[2]).to_bits());
    }
    out
}

fn check(name: &str, n: &dyn Noise) {
    let (mut want, got) = (expected(name), actual(n));
    // The reference also holds volume passes, which only terrain used.
    want.truncate(got.len());
    assert_eq!(want.len(), got.len(), "{name}: value count");
    for (i, (w, g)) in want.iter().zip(&got).enumerate() {
        assert_eq!(
            w,
            g,
            "{name}: value {i}: expected {} got {}",
            f32::from_bits(*w),
            f32::from_bits(*g)
        );
    }
}

#[test]
fn perlin_matches_vanilla() {
    for seed in [0i64, 42, -987_654_321] {
        let x = || rnd(XoroshiroRandom::new, seed);
        let l = || rnd(LegacyRandom::new, seed);
        check(&format!("perlin xoro {seed}"), &PerlinNoise::new(&mut x()));
        check(
            &format!("perlin legacy {seed}"),
            &PerlinNoise::new(&mut l()),
        );
    }
}

#[test]
fn normal_noise_from_old_parameters_matches_vanilla() {
    let cases: [(i32, &[f64]); 4] = [
        (-7, &[1.0]),
        (-9, &[1.0, 1.0, 0.0, 1.0]),
        (-3, &[1.5, 0.0, 2.0, 0.5, 1.0]),
        (0, &[1.0, 1.0, 1.0]),
    ];
    for (i, (first, amplitudes)) in cases.iter().enumerate() {
        let noise = NormalNoise::create_parity(*first, amplitudes);
        let Some(noise) = noise else { continue };
        let seed = 1234 + i64::from(java::count(i));
        check(
            &format!("normal-parity {i} xoro"),
            &noise.create(&mut XoroshiroRandom::new(seed)),
        );
        check(
            &format!("normal-parity {i} legacy"),
            &noise.create(&mut LegacyRandom::new(seed)),
        );
    }
}

#[test]
fn normal_noise_normalisation_modes_match_vanilla() {
    let enabled = NormalNoise::new(2.5, -5, 4, Normalization::Enabled, &[]);
    check(
        "normal-enabled xoro",
        &enabled.create(&mut XoroshiroRandom::new(7)),
    );
    let disabled = NormalNoise::new(1.0, -4, 3, Normalization::Disabled, &[]);
    check(
        "normal-disabled xoro",
        &disabled.create(&mut XoroshiroRandom::new(7)),
    );
    let legacy = NormalNoise::new(1.0, -6, 4, Normalization::Legacy, &[1.0, 0.0, 1.0, 1.0]);
    check(
        "normal-legacy xoro",
        &legacy.create(&mut XoroshiroRandom::new(7)),
    );
}
