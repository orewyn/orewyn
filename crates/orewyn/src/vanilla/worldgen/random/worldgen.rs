//! `WorldgenRandom`: a Xoroshiro generator read through `LegacyRandomSource`'s methods.
//!
//! In 26.4.1 the class extends `LegacyRandomSource` and only replaces `next(bits)`, so
//! `nextInt(bound)`, `nextDouble` and the others follow the legacy algorithms over the top bits
//! of the Xoroshiro stream, not Xoroshiro's own methods.

use super::draws::legacy_draws;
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

    legacy_draws!();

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
