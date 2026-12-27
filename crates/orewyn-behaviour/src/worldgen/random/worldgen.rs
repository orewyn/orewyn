//! The world generation random: a Xoroshiro generator read through the legacy methods.
//!
//! In 26.4.1 only the source of the bits is Xoroshiro, so bounded integers, doubles and the others
//! follow the legacy algorithms over the top bits of the Xoroshiro stream, not Xoroshiro's own
//! methods.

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
}

/// The positional factory of a [`WorldgenRandom`]: its generators wrap Xoroshiro ones.
// ponytail: in vanilla, forking a positional factory returns the plain Xoroshiro factory, whose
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
