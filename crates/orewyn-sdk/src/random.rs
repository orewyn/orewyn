//! A seeded generator for each entity or chunk.
//!
//! A plugin has no clock and no system random source. The generator is
//! seeded by the values that the plugin owns: an ID, the tick and a salt
//! such as the world name. The same seeds give the same numbers on every
//! machine.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! let mut a = Random::seeded(7, 42, 1);
//! let mut b = Random::seeded(7, 42, 1);
//! assert_eq!(a.next_u64(), b.next_u64());
//! assert!(a.below(10) < 10);
//! ```

/// A `SplitMix64` generator: small, fast and the same everywhere.
#[derive(Debug, Clone)]
pub struct Random {
    state: u64,
}

impl Random {
    /// A generator for one `id` (an entity or a chunk) at one `tick`, with a `salt`
    /// such as a hash of the world name.
    #[must_use]
    pub const fn seeded(salt: u64, id: u64, tick: u64) -> Self {
        let mut r = Self { state: salt };
        r.state ^= id.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        r.state = r.state.rotate_left(23) ^ tick.wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        r
    }

    /// The next 64 random bits.
    pub const fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from 0 up to, not including, `bound`. It is 0 when `bound` is 0.
    pub const fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            return 0;
        }
        self.next_u64() % bound
    }

    /// A number from 0 up to 1, not including 1.
    #[allow(clippy::cast_precision_loss, reason = "53 bits fit a double exactly")]
    pub const fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A hash of a name, for a salt. FNV-1a: the same on every machine.
#[must_use]
pub const fn hash_name(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut h = 0xCBF2_9CE4_8422_2325_u64;
    let mut i = 0;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x0100_0000_01B3);
        i += 1;
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn different_ids_differ_and_ticks_differ() {
        let a = Random::seeded(1, 1, 1).next_u64();
        assert_ne!(a, Random::seeded(1, 2, 1).next_u64());
        assert_ne!(a, Random::seeded(1, 1, 2).next_u64());
    }

    #[test]
    fn unit_stays_below_one() {
        let mut r = Random::seeded(0, 0, 0);
        assert!((0..1000).all(|_| r.unit() < 1.0));
    }
}
