//! Tests against values from the vanilla server's classes (`reference/NoiseReference.java`).

use super::{Noise, NormalNoise, Normalization, PerlinNoise, SmearedPerlinNoise, create_fbm_set};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource, XoroshiroRandom};
use crate::vanilla::worldgen::volume::Volume;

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

/// The same values from a noise: 40 points, 10 plane points, 4 far points, two volume passes.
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
    let mut volume = Volume::new([5, 6, 4], [-3, 60, 10]);
    (volume.step_x, volume.step_y, volume.step_z) = (4, 8, 4);
    let mut buffer = vec![0.0_f32; volume.size()];
    n.add_to_volume(&mut buffer, &volume, 0.37, 0.91, 1.5);
    n.add_to_volume(&mut buffer, &volume, 1.1, 0.07, 0.5);
    out.extend(buffer.iter().map(|v| v.to_bits()));
    out
}

fn check(name: &str, n: &dyn Noise) {
    let (want, got) = (expected(name), actual(n));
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
fn perlin_and_smeared_match_vanilla() {
    for seed in [0i64, 42, -987_654_321] {
        let x = || rnd(XoroshiroRandom::new, seed);
        let l = || rnd(LegacyRandom::new, seed);
        check(&format!("perlin xoro {seed}"), &PerlinNoise::new(&mut x()));
        check(
            &format!("perlin legacy {seed}"),
            &PerlinNoise::new(&mut l()),
        );
        check(
            &format!("smeared xoro {seed}"),
            &SmearedPerlinNoise::new(&mut x(), 0.4),
        );
        check(
            &format!("smeared legacy {seed}"),
            &SmearedPerlinNoise::new(&mut l(), 0.4),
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

#[test]
fn blended_noise_stacks_match_vanilla() {
    // The overworld's values: xz_scale 0.25, y_scale 0.125, y_factor 160, smear 8.
    let y_multiplier = 684.412 * 0.125;
    let mut x = XoroshiroRandom::new(99);
    let set = create_fbm_set(&mut x, y_multiplier, 8.0, 160.0);
    let Some(set) = set else { return };
    check("blended-min xoro", &set.min_limit);
    check("blended-max xoro", &set.max_limit);
    check("blended-main xoro", &set.main);
    let mut l = LegacyRandom::new(99);
    let Some(set) = create_fbm_set(&mut l, y_multiplier, 8.0, 160.0) else {
        return;
    };
    check("blended-min legacy", &set.min_limit);
    check("blended-max legacy", &set.max_limit);
    check("blended-main legacy", &set.main);
}
