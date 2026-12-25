//! Vanilla's random sources: the legacy 48-bit generator that `java.util.Random`
//! uses and the Xoroshiro128++ generator, each with its positional factory.

mod any;
mod draws;
mod gaussian;
mod java_random;
mod legacy;
mod support;
mod worldgen;
mod xoroshiro;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod worldgen_tests;

use crate::vanilla::worldgen::math::java;
pub use any::{Algorithm, WorldFactory, WorldRandom};
pub use java_random::JavaRandom;
pub use legacy::{LegacyPositionalFactory, LegacyRandom};
pub use support::{get_seed, java_string_hash, seed_from_text, shuffle};
pub use worldgen::{WorldgenFactory, WorldgenRandom};
pub use xoroshiro::{XoroshiroFactory, XoroshiroRandom};

/// `net.minecraft.util.RandomSource`: the operations worldgen uses.
///
/// Bounds must be positive. Vanilla throws on a bound of zero or less; these
/// methods return 0 instead because no caller can pass one (the bounds come
/// from constants and validated data).
// ponytail: no error for a non-positive bound. Upgrade path: a checked
// variant if a datapack value can ever reach a bound directly.
pub trait RandomSource: Sized {
    /// The positional factory that [`fork_positional`](Self::fork_positional) makes.
    type Factory: PositionalFactory<Source = Self>;

    /// `nextInt()`: 32 random bits.
    fn next_int(&mut self) -> i32;
    /// `nextInt(bound)`: a value in `0..bound`.
    fn next_int_bounded(&mut self, bound: i32) -> i32;
    /// `nextLong()`.
    fn next_long(&mut self) -> i64;
    /// `nextBoolean()`.
    fn next_boolean(&mut self) -> bool;
    /// `nextFloat()`: in `[0, 1)`.
    fn next_float(&mut self) -> f32;
    /// `nextDouble()`: in `[0, 1)`.
    fn next_double(&mut self) -> f64;
    /// `nextGaussian()`: the Marsaglia polar method, as vanilla does for both generators.
    fn next_gaussian(&mut self) -> f64;
    /// `setSeed(seed)`.
    fn set_seed(&mut self, seed: i64);
    /// `fork()`: a new generator seeded from this one.
    #[must_use]
    fn fork(&mut self) -> Self;
    /// `forkPositional()`: a factory seeded from this generator.
    fn fork_positional(&mut self) -> Self::Factory;

    /// `Util.shuffle(list, random)`: from the end, each element swaps with a drawn one below it.
    fn shuffle<T>(&mut self, list: &mut [T]) {
        for i in (1..list.len()).rev() {
            let j = java::index(self.next_int_bounded(java::count(i) + 1));
            list.swap(i, j);
        }
    }

    /// `nextInt(origin, bound)`: a value in `origin..bound`.
    fn next_int_between(&mut self, origin: i32, bound: i32) -> i32 {
        origin.wrapping_add(self.next_int_bounded(bound.wrapping_sub(origin)))
    }

    /// `nextInt(origin, maxInclusive)`: a value in `origin..=max`.
    fn next_int_between_inclusive(&mut self, origin: i32, max_inclusive: i32) -> i32 {
        origin
            .wrapping_add(self.next_int_bounded(max_inclusive.wrapping_sub(origin).wrapping_add(1)))
    }

    /// `consumeCount(n)`: draw and drop `n` values.
    fn consume_count(&mut self, count: usize) {
        for _ in 0..count {
            self.next_int();
        }
    }

    /// `triangle(center, maxDeviation)`.
    fn triangle(&mut self, center: f64, max_deviation: f64) -> f64 {
        center + max_deviation * (self.next_double() - self.next_double())
    }

    /// `nextFloat() * (max - min) + min`, as `Mth.randomBetween` does.
    fn next_float_between(&mut self, min: f32, max: f32) -> f32 {
        self.next_float() * (max - min) + min
    }
}

/// `net.minecraft.world.level.levelgen.PositionalRandomFactory`.
pub trait PositionalFactory {
    /// The generator this factory makes.
    type Source: RandomSource;

    /// `at(x, y, z)`: a generator for a block position.
    fn at(&self, x: i32, y: i32, z: i32) -> Self::Source;
    /// `fromHashOf(name)`: a generator for a resource name.
    fn with_hash_of(&self, name: &str) -> Self::Source;
    /// `fromSeed(seed)`: a generator for a seed (the Xoroshiro factory mixes in its own seeds, the legacy one does not).
    fn with_seed(&self, seed: i64) -> Self::Source;
}
