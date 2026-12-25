//! `java.util.Random`, which a few worldgen steps use directly.

use super::gaussian::next_gaussian;
use crate::vanilla::worldgen::math::java;

const MULTIPLIER: i64 = 0x5_DEEC_E66D;
const MASK: i64 = (1 << 48) - 1;

/// `java.util.Random`: the same 48-bit generator as [`LegacyRandom`](super::LegacyRandom),
/// without the `RandomSource` extras.
#[derive(Clone, Debug)]
pub struct JavaRandom {
    seed: i64,
    next_gaussian: Option<f64>,
}

impl JavaRandom {
    /// `new Random(seed)`.
    #[must_use]
    pub fn new(seed: i64) -> Self {
        Self {
            seed: (seed ^ MULTIPLIER) & MASK,
            next_gaussian: None,
        }
    }

    /// `next(bits)`.
    pub fn next(&mut self, bits: u32) -> i32 {
        self.seed = self.seed.wrapping_mul(MULTIPLIER).wrapping_add(0xB) & MASK;
        java::l2i(self.seed >> (48 - bits))
    }

    /// `nextInt()`.
    pub fn next_int(&mut self) -> i32 {
        self.next(32)
    }

    /// `nextFloat()`.
    pub fn next_float(&mut self) -> f32 {
        #[allow(clippy::cast_precision_loss, reason = "24 bits are exact")]
        let bits = self.next(24) as f32;
        bits * 5.960_464_5e-8
    }

    /// `nextLong()`.
    pub fn next_long(&mut self) -> i64 {
        (i64::from(self.next(32)) << 32).wrapping_add(i64::from(self.next(32)))
    }

    /// `nextDouble()`.
    pub fn next_double(&mut self) -> f64 {
        let high = i64::from(self.next(26)) << 27;
        java::l2d(high + i64::from(self.next(27))) * 1.110_223_024_625_156_5e-16
    }

    /// `nextGaussian()`.
    pub fn next_gaussian(&mut self) -> f64 {
        let mut cache = self.next_gaussian.take();
        let value = next_gaussian(&mut cache, || self.next_double());
        self.next_gaussian = cache;
        value
    }
}
