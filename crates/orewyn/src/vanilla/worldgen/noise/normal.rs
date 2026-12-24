//! `NormalNoise`: the noise that biomes and terrain parameters sample.

use super::{NoiseStack, PerlinNoise};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::math::pow2;
use crate::vanilla::worldgen::random::{PositionalFactory, RandomSource};

pub(super) const INPUT_FACTOR: f64 = 1.018_126_888_217_522_7;
const TARGET_DEVIATION: f64 = 0.333_333_333_333_333_3;
const PERLIN_STANDARD_DEVIATION: f64 = 0.270_224_783_124_521_1;

/// `NormalNoise.Normalization`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Normalization {
    /// No normalisation.
    Disabled,
    /// Amplitudes scaled to the target deviation.
    Enabled,
    /// Enabled, then rescaled to the factor of versions before 26.1.
    Legacy,
}

/// One octave: its index, frequency and amplitude.
#[derive(Clone, Copy, Debug)]
struct Octave {
    index: i32,
    frequency: f64,
    amplitude: f64,
}

impl Octave {
    /// The name that seeds this octave's noise.
    fn seed(self) -> String {
        format!("octave_{}", self.index)
    }
}

/// `NormalNoise`: parameters and the factors computed from them.
#[derive(Clone, Debug)]
pub struct NormalNoise {
    octaves: Vec<Octave>,
    pub(super) normalization_factor: f64,
    pub(super) base_octave: i32,
    pub(super) base_amplitude: f64,
    /// One modifier for each octave, the absent ones included.
    pub(super) modifiers: Vec<f64>,
}

fn amplitude_modifier(modifiers: &[f64], index: usize) -> f64 {
    if modifiers.is_empty() {
        1.0
    } else {
        modifiers.get(index).copied().unwrap_or(0.0)
    }
}

fn build_octaves(
    base_octave: i32,
    base_amplitude: f64,
    count: usize,
    normalize: bool,
    modifiers: &[f64],
) -> Vec<Octave> {
    let mut frequency = pow2(base_octave);
    let mut amplitude = base_amplitude;
    if normalize {
        let n = java::count(count);
        amplitude = base_amplitude * (pow2(n - 1) / (pow2(n) - 1.0));
    }
    let mut octaves = Vec::with_capacity(count);
    for i in 0..count {
        let modifier = amplitude_modifier(modifiers, i);
        if modifier != 0.0 {
            octaves.push(Octave {
                index: base_octave + java::count(i),
                frequency,
                amplitude: amplitude * modifier,
            });
        }
        frequency *= 2.0;
        amplitude *= 0.5;
    }
    octaves
}

fn estimate_deviation(octaves: &[Octave]) -> f64 {
    let mut variance = 0.0;
    for octave in octaves {
        let layer = PERLIN_STANDARD_DEVIATION * octave.amplitude.abs();
        variance += layer * layer;
    }
    variance.sqrt()
}

fn normalization_factor(target_amplitude: f64, octaves: &[Octave]) -> f64 {
    let deviation = estimate_deviation(octaves);
    if deviation == 0.0 {
        return 0.0;
    }
    (target_amplitude * TARGET_DEVIATION) / (deviation * 2.0_f64.sqrt())
}

fn parity_normalization_factor(base_amplitude: f64, count: usize, modifiers: &[f64]) -> f64 {
    let mut span: Option<(usize, usize)> = None;
    for i in 0..count {
        if amplitude_modifier(modifiers, i) != 0.0 {
            span = Some(span.map_or((i, i), |(lo, hi)| (lo.min(i), hi.max(i))));
        }
    }
    // Vanilla's min/max start at MAX/MIN, so with no octave the span is negative.
    let width = span.map_or(i32::MIN.wrapping_sub(i32::MAX), |(lo, hi)| {
        java::count(hi) - java::count(lo)
    });
    base_amplitude * 0.5 * TARGET_DEVIATION / (0.1 * (1.0 + 1.0 / f64::from(width + 1)))
}

impl NormalNoise {
    /// The `NormalNoise` for the given parameters (`base_amplitude`, `base_octave`,
    /// `octave_count`, `normalize` and `amplitude_modifiers` of a noise JSON file).
    #[must_use]
    pub fn new(
        base_amplitude: f64,
        base_octave: i32,
        octave_count: usize,
        normalization: Normalization,
        amplitude_modifiers: &[f64],
    ) -> Self {
        let octaves = build_octaves(
            base_octave,
            base_amplitude,
            octave_count,
            normalization != Normalization::Disabled,
            amplitude_modifiers,
        );
        let target: f64 = octaves.iter().map(|o| o.amplitude.abs()).sum();
        let mut factor = normalization_factor(target, &octaves);
        if normalization == Normalization::Legacy && factor != 0.0 {
            factor = parity_normalization_factor(base_amplitude, octave_count, amplitude_modifiers);
        }
        Self {
            octaves,
            normalization_factor: factor,
            base_octave,
            base_amplitude,
            modifiers: if amplitude_modifiers.is_empty() {
                vec![1.0; octave_count]
            } else {
                amplitude_modifiers.to_vec()
            },
        }
    }

    /// `NormalNoise.createParity(firstOctave, amplitudes)`: the old `firstOctave` and
    /// `amplitudes` form of a noise definition.
    #[must_use]
    pub fn create_parity(first_octave: i32, amplitudes: &[f64]) -> Option<Self> {
        if amplitudes.is_empty() {
            return None;
        }
        let octaves = build_octaves(first_octave, 1.0, amplitudes.len(), true, amplitudes);
        let target: f64 = octaves.iter().map(|o| o.amplitude.abs()).sum();
        let new_factor = normalization_factor(target, &octaves);
        let base = if new_factor == 0.0 {
            1.0
        } else {
            parity_normalization_factor(1.0, amplitudes.len(), amplitudes) / new_factor
        };
        let modifiers: Vec<f64> = if amplitudes.iter().all(|&m| m == 1.0) {
            Vec::new()
        } else {
            amplitudes.to_vec()
        };
        Some(Self::new(
            base,
            first_octave,
            amplitudes.len(),
            Normalization::Enabled,
            &modifiers,
        ))
    }

    /// `create(random)`: the noise, seeded from `random`.
    pub fn create<R: RandomSource>(&self, random: &mut R) -> NoiseStack {
        let first = random.fork_positional();
        let second = random.fork_positional();
        let mut stack = NoiseStack::builder();
        for octave in &self.octaves {
            let seed = octave.seed();
            let mut first_random = first.with_hash_of(&seed);
            let mut second_random = second.with_hash_of(&seed);
            let value_factor = java::d2f(self.normalization_factor * octave.amplitude);
            stack = stack.add(
                PerlinNoise::new(&mut first_random),
                octave.frequency,
                value_factor,
            );
            stack = stack.add(
                PerlinNoise::new(&mut second_random),
                octave.frequency * INPUT_FACTOR,
                value_factor,
            );
        }
        stack.build()
    }
}
