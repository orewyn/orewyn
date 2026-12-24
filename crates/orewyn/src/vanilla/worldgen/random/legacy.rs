//! `LegacyRandomSource`: the 48-bit linear congruential generator.

use super::gaussian::next_gaussian;
use super::support::{get_seed, java_string_hash};
use super::{PositionalFactory, RandomSource};
use crate::vanilla::worldgen::math::java;

const MULTIPLIER: i64 = 0x5_DEEC_E66D;
const MASK: i64 = (1 << 48) - 1;

/// `LegacyRandomSource`.
#[derive(Clone, Debug)]
pub struct LegacyRandom {
    seed: i64,
    gaussian: Option<f64>,
}

impl LegacyRandom {
    /// `new LegacyRandomSource(seed)`.
    #[must_use]
    pub fn new(seed: i64) -> Self {
        Self {
            seed: (seed ^ MULTIPLIER) & MASK,
            gaussian: None,
        }
    }

    /// `next(bits)`: the top `bits` of the next 48-bit state.
    fn next(&mut self, bits: u32) -> i32 {
        self.seed = self.seed.wrapping_mul(MULTIPLIER).wrapping_add(0xB) & MASK;
        java::l2i(self.seed >> (48 - bits))
    }
}

impl RandomSource for LegacyRandom {
    type Factory = LegacyPositionalFactory;

    fn next_int(&mut self) -> i32 {
        self.next(32)
    }

    fn next_int_bounded(&mut self, bound: i32) -> i32 {
        if bound <= 0 {
            return 0;
        }
        if bound & (bound - 1) == 0 {
            return java::l2i((i64::from(bound) * i64::from(self.next(31))) >> 31);
        }
        loop {
            let bits = self.next(31);
            let value = bits % bound;
            if bits.wrapping_sub(value).wrapping_add(bound - 1) >= 0 {
                return value;
            }
        }
    }

    fn next_long(&mut self) -> i64 {
        let high = i64::from(self.next(32)) << 32;
        high.wrapping_add(i64::from(self.next(32)))
    }

    fn next_boolean(&mut self) -> bool {
        self.next(1) != 0
    }

    fn next_float(&mut self) -> f32 {
        java::i2f(self.next(24)) * 5.960_464_5e-8
    }

    fn next_double(&mut self) -> f64 {
        let high = i64::from(self.next(26)) << 27;
        java::l2d(high + i64::from(self.next(27))) * 1.110_223_024_625_156_5e-16
    }

    fn next_gaussian(&mut self) -> f64 {
        let mut cache = self.gaussian.take();
        let value = next_gaussian(&mut cache, || self.next_double());
        self.gaussian = cache;
        value
    }

    fn set_seed(&mut self, seed: i64) {
        self.seed = (seed ^ MULTIPLIER) & MASK;
        self.gaussian = None;
    }

    fn fork(&mut self) -> Self {
        Self::new(self.next_long())
    }

    fn fork_positional(&mut self) -> LegacyPositionalFactory {
        LegacyPositionalFactory {
            seed: self.next_long(),
        }
    }
}

/// `LegacyPositionalRandomFactory`.
#[derive(Clone, Copy, Debug)]
pub struct LegacyPositionalFactory {
    seed: i64,
}

impl LegacyPositionalFactory {
    /// A factory with the given seed.
    #[must_use]
    pub fn new(seed: i64) -> Self {
        Self { seed }
    }
}

impl PositionalFactory for LegacyPositionalFactory {
    type Source = LegacyRandom;

    fn at(&self, x: i32, y: i32, z: i32) -> LegacyRandom {
        LegacyRandom::new(get_seed(x, y, z) ^ self.seed)
    }

    fn with_hash_of(&self, name: &str) -> LegacyRandom {
        LegacyRandom::new(i64::from(java_string_hash(name)) ^ self.seed)
    }

    fn with_seed(&self, seed: i64) -> LegacyRandom {
        LegacyRandom::new(seed)
    }
}
