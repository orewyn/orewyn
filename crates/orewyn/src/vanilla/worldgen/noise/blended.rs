//! The octave stacks of `BlendedNoise`, the terrain's base noise.

use super::{NoiseStack, SmearedPerlinNoise};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::math::pow2;
use crate::vanilla::worldgen::random::RandomSource;

/// `BlendedNoise.createFbm`: smeared Perlin octaves from `first_octave` up to octave 0.
///
/// Returns `None` for a positive first octave, which vanilla refuses.
pub fn create_fbm<R: RandomSource>(
    random: &mut R,
    first_octave: i32,
    smear_scale_y: f64,
    value_factor: f64,
) -> Option<NoiseStack> {
    if first_octave > 0 {
        return None;
    }
    let octaves = 1 - first_octave;
    let mut factor = 1.0;
    let mut value_factor = value_factor / (pow2(octaves) - 1.0);
    let mut stack = NoiseStack::builder();
    for _ in 0..octaves {
        stack = stack.add(
            SmearedPerlinNoise::new(random, smear_scale_y * factor),
            factor,
            java::d2f(value_factor),
        );
        factor /= 2.0;
        value_factor *= 2.0;
    }
    Some(stack.build())
}

/// `BlendedNoise.FbmSet`: the three stacks, in the order that they take random numbers.
pub struct FbmSet {
    /// The lower limit noise.
    pub min_limit: NoiseStack,
    /// The upper limit noise.
    pub max_limit: NoiseStack,
    /// The noise that blends between the limits.
    pub main: NoiseStack,
}

/// `BlendedNoise.createFbmSet`, with the constants of the terrain noise.
///
/// `y_multiplier` is `684.412 * y_scale`, and `smear_scale_multiplier` and `y_factor`
/// come from the noise settings.
pub fn create_fbm_set<R: RandomSource>(
    random: &mut R,
    y_multiplier: f64,
    smear_scale_multiplier: f64,
    y_factor: f64,
) -> Option<FbmSet> {
    let limit_smear_scale_y = y_multiplier * smear_scale_multiplier;
    let main_smear_scale_y = limit_smear_scale_y / y_factor;
    let limit_factor = f64::from(0.999_984_74_f32);
    let min_limit = create_fbm(random, -15, limit_smear_scale_y, limit_factor)?;
    let max_limit = create_fbm(random, -15, limit_smear_scale_y, limit_factor)?;
    let main = create_fbm(random, -7, main_smear_scale_y, 12.75)?;
    Some(FbmSet {
        min_limit,
        max_limit,
        main,
    })
}
