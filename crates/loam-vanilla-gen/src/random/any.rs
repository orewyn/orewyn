//! The random algorithm that a world uses for its noises and positional sources: Xoroshiro, or
//! the legacy generator where the noise settings say `legacy_random_source`.

use super::{
    LegacyPositionalFactory, LegacyRandom, PositionalFactory, RandomSource, XoroshiroFactory,
    XoroshiroRandom,
};

/// `WorldgenRandom.Algorithm`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm {
    /// `java.util.Random`'s generator.
    Legacy,
    /// Xoroshiro128++.
    Xoroshiro,
}

impl Algorithm {
    /// `newInstance(seed)`.
    #[must_use]
    pub fn new_random(self, seed: i64) -> WorldRandom {
        match self {
            Self::Legacy => WorldRandom::Legacy(LegacyRandom::new(seed)),
            Self::Xoroshiro => WorldRandom::Xoroshiro(XoroshiroRandom::new(seed)),
        }
    }
}

/// A random source of either algorithm.
#[derive(Clone, Debug)]
pub enum WorldRandom {
    /// The legacy generator.
    Legacy(LegacyRandom),
    /// Xoroshiro.
    Xoroshiro(XoroshiroRandom),
}

/// A positional factory of either algorithm.
#[derive(Clone, Copy, Debug)]
pub enum WorldFactory {
    /// The legacy factory.
    Legacy(LegacyPositionalFactory),
    /// The Xoroshiro factory.
    Xoroshiro(XoroshiroFactory),
}

macro_rules! each {
    ($value:expr, $random:ident => $body:expr) => {
        match $value {
            WorldRandom::Legacy($random) => $body,
            WorldRandom::Xoroshiro($random) => $body,
        }
    };
}

impl RandomSource for WorldRandom {
    type Factory = WorldFactory;

    fn next_int(&mut self) -> i32 {
        each!(self, r => r.next_int())
    }

    fn next_int_bounded(&mut self, bound: i32) -> i32 {
        each!(self, r => r.next_int_bounded(bound))
    }

    fn next_long(&mut self) -> i64 {
        each!(self, r => r.next_long())
    }

    fn next_boolean(&mut self) -> bool {
        each!(self, r => r.next_boolean())
    }

    fn next_float(&mut self) -> f32 {
        each!(self, r => r.next_float())
    }

    fn next_double(&mut self) -> f64 {
        each!(self, r => r.next_double())
    }

    fn next_gaussian(&mut self) -> f64 {
        each!(self, r => r.next_gaussian())
    }

    fn set_seed(&mut self, seed: i64) {
        each!(self, r => r.set_seed(seed));
    }

    fn consume_count(&mut self, count: usize) {
        each!(self, r => r.consume_count(count));
    }

    fn fork(&mut self) -> Self {
        match self {
            Self::Legacy(r) => Self::Legacy(r.fork()),
            Self::Xoroshiro(r) => Self::Xoroshiro(r.fork()),
        }
    }

    fn fork_positional(&mut self) -> WorldFactory {
        match self {
            Self::Legacy(r) => WorldFactory::Legacy(r.fork_positional()),
            Self::Xoroshiro(r) => WorldFactory::Xoroshiro(r.fork_positional()),
        }
    }
}

impl PositionalFactory for WorldFactory {
    type Source = WorldRandom;

    fn at(&self, x: i32, y: i32, z: i32) -> WorldRandom {
        match self {
            Self::Legacy(f) => WorldRandom::Legacy(f.at(x, y, z)),
            Self::Xoroshiro(f) => WorldRandom::Xoroshiro(f.at(x, y, z)),
        }
    }

    fn with_hash_of(&self, name: &str) -> WorldRandom {
        match self {
            Self::Legacy(f) => WorldRandom::Legacy(f.with_hash_of(name)),
            Self::Xoroshiro(f) => WorldRandom::Xoroshiro(f.with_hash_of(name)),
        }
    }

    fn with_seed(&self, seed: i64) -> WorldRandom {
        match self {
            Self::Legacy(f) => WorldRandom::Legacy(f.with_seed(seed)),
            Self::Xoroshiro(f) => WorldRandom::Xoroshiro(f.with_seed(seed)),
        }
    }
}

impl From<XoroshiroFactory> for WorldFactory {
    fn from(factory: XoroshiroFactory) -> Self {
        Self::Xoroshiro(factory)
    }
}
