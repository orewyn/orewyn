//! Structure placements: which chunks of a set may hold a start, from the seed alone.

use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// `WorldgenRandom.setLargeFeatureSeed`.
#[must_use]
pub fn large_feature_random(seed: i64, x: i32, z: i32) -> LegacyRandom {
    let mut random = LegacyRandom::new(seed);
    let (a, b) = (random.next_long(), random.next_long());
    random.set_seed(i64::from(x).wrapping_mul(a) ^ i64::from(z).wrapping_mul(b) ^ seed);
    random
}
