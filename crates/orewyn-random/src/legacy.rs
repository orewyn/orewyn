//! `LegacyRandomSource`: the 48-bit linear congruential generator.

use super::draws::legacy_draws;
use super::gaussian::next_gaussian;
use super::support::{get_seed, java_string_hash};
use super::{PositionalFactory, RandomSource};
use crate::java;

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

    /// `java.util.Random.nextBytes(out)`: the bytes of each `nextInt`, the low byte first.
    pub fn next_bytes(&mut self, out: &mut [u8]) {
        for chunk in out.chunks_mut(4) {
            let bytes = self.next(32).to_le_bytes();
            chunk.copy_from_slice(bytes.get(..chunk.len()).unwrap_or_default());
        }
    }
}

impl RandomSource for LegacyRandom {
    type Factory = LegacyPositionalFactory;

    legacy_draws!();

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
