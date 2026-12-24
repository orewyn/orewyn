//! `WorldgenRandom`: a Xoroshiro generator read through `LegacyRandomSource`'s methods.
//!
//! In 26.4.1 the class extends `LegacyRandomSource` and only replaces `next(bits)`, so
//! `nextInt(bound)`, `nextDouble` and the others follow the legacy algorithms over the top bits
//! of the Xoroshiro stream, not Xoroshiro's own methods.

use super::gaussian::next_gaussian;
use super::{PositionalFactory, RandomSource, XoroshiroFactory, XoroshiroRandom};
use crate::vanilla::worldgen::math::java;

/// `WorldgenRandom` over a `XoroshiroRandomSource`.
#[derive(Clone, Debug)]
pub struct WorldgenRandom {
    source: XoroshiroRandom,
    gaussian: Option<f64>,
}

impl WorldgenRandom {
    /// `new WorldgenRandom(new XoroshiroRandomSource(seed))`.
    #[must_use]
    pub fn new(seed: i64) -> Self {
        Self {
            source: XoroshiroRandom::new(seed),
            gaussian: None,
        }
    }

    /// `next(bits)`: the top `bits` of the next Xoroshiro long.
    fn next(&mut self, bits: u32) -> i32 {
        java::l2i((self.source.next_long().cast_unsigned() >> (64 - bits)).cast_signed())
    }

    /// `setDecorationSeed(seed, x, z)`: returns the decoration seed.
    pub fn set_decoration_seed(&mut self, seed: i64, x: i32, z: i32) -> i64 {
        self.set_seed(seed);
        let x_scale = self.next_long() | 1;
        let z_scale = self.next_long() | 1;
        let result = i64::from(x)
            .wrapping_mul(x_scale)
            .wrapping_add(i64::from(z).wrapping_mul(z_scale))
            ^ seed;
        self.set_seed(result);
        result
    }

    /// `setFeatureSeed(seed, index, step)`.
    pub fn set_feature_seed(&mut self, seed: i64, index: i32, step: i32) {
        self.set_seed(
            seed.wrapping_add(i64::from(index))
                .wrapping_add(10000 * i64::from(step)),
        );
    }
}

/// The positional factory of a [`WorldgenRandom`]: its generators wrap Xoroshiro ones.
// ponytail: vanilla's `WorldgenRandom.forkPositional` returns the plain Xoroshiro factory, whose
// generators use Xoroshiro's own methods. No feature forks a positional factory yet. Upgrade path:
// return `XoroshiroFactory` from a separate method where one does.
#[derive(Clone, Copy, Debug)]
pub struct WorldgenFactory(XoroshiroFactory);

impl PositionalFactory for WorldgenFactory {
    type Source = WorldgenRandom;

    fn at(&self, x: i32, y: i32, z: i32) -> WorldgenRandom {
        WorldgenRandom {
            source: self.0.at(x, y, z),
            gaussian: None,
        }
    }

    fn with_hash_of(&self, name: &str) -> WorldgenRandom {
        WorldgenRandom {
            source: self.0.with_hash_of(name),
            gaussian: None,
        }
    }

    fn with_seed(&self, seed: i64) -> WorldgenRandom {
        WorldgenRandom {
            source: self.0.with_seed(seed),
            gaussian: None,
        }
    }
}

impl RandomSource for WorldgenRandom {
    type Factory = WorldgenFactory;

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
        self.source.set_seed(seed);
    }

    fn fork(&mut self) -> Self {
        Self {
            source: self.source.fork(),
            gaussian: None,
        }
    }

    fn fork_positional(&mut self) -> WorldgenFactory {
        WorldgenFactory(self.source.fork_positional())
    }
}
