//! `LegacyFbmInitializer.createForLegacyNetherBiome`: the Nether's climate noises, which still
//! take their octaves from one random stream, as versions before 1.18 did.

use super::normal::INPUT_FACTOR;
use super::{NoiseStack, NormalNoise, PerlinNoise};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::math::pow2;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// The random values that one Perlin noise takes, which a skipped octave consumes.
const VALUES_PER_OCTAVE: usize = 262;

impl NormalNoise {
    /// `createForLegacyNetherBiome(random)`: `None` when an octave would be above octave 0,
    /// which vanilla refuses.
    #[must_use]
    pub fn create_for_legacy_nether_biome(&self, random: &mut LegacyRandom) -> Option<NoiseStack> {
        let first = fbm(random, self.base_octave, &self.modifiers)?;
        let second = fbm(random, self.base_octave, &self.modifiers)?;
        let factor = java::d2f(self.normalization_factor * self.base_amplitude);
        let stack = NoiseStack::builder()
            .add_stack(first, 1.0, factor)
            .add_stack(second, INPUT_FACTOR, factor);
        Some(stack.build())
    }
}

/// One octave stack: the noise of octave 0 first, then downwards.
fn fbm(random: &mut LegacyRandom, first_octave: i32, modifiers: &[f64]) -> Option<NoiseStack> {
    let zero = usize::try_from(first_octave.checked_neg()?).ok()?;
    let count = modifiers.len();
    if count == 0 || zero < count - 1 {
        return None;
    }
    let used = |i: usize| modifiers.get(i).is_some_and(|m| *m != 0.0);
    let mut levels: Vec<Option<PerlinNoise>> = vec![None; count];
    let octave_zero = PerlinNoise::new(random);
    if used(zero) {
        levels[zero] = Some(octave_zero);
    }
    for i in (0..zero).rev() {
        if used(i) {
            levels[i] = Some(PerlinNoise::new(random));
        } else {
            random.consume_count(VALUES_PER_OCTAVE);
        }
    }
    let mut frequency = pow2(first_octave);
    let n = i32::try_from(count).ok()?;
    let mut value = pow2(n - 1) / (pow2(n) - 1.0);
    let mut stack = NoiseStack::builder();
    for (level, modifier) in levels.into_iter().zip(modifiers) {
        if let Some(noise) = level {
            stack = stack.add(noise, frequency, java::d2f(value * modifier));
        }
        frequency *= 2.0;
        value /= 2.0;
    }
    Some(stack.build())
}
