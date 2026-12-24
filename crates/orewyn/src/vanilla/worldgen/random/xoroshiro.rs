//! `XoroshiroRandomSource`: Xoroshiro128++ with vanilla's seed upgrade.

use crate::vanilla::worldgen::math::java;
use md5::{Digest, Md5};

use super::gaussian::next_gaussian;
use super::support::get_seed;
use super::{PositionalFactory, RandomSource};

const GOLDEN_RATIO_64: i64 = -7_046_029_254_386_353_131;
const SILVER_RATIO_64: i64 = 7_640_891_576_956_012_809;

/// `RandomSupport.mixStafford13`.
fn mix_stafford13(z: i64) -> i64 {
    let z = (z ^ (z.cast_unsigned() >> 30).cast_signed()).wrapping_mul(-4_658_895_280_553_007_687);
    let z = (z ^ (z.cast_unsigned() >> 27).cast_signed()).wrapping_mul(-7_723_592_293_110_705_685);
    z ^ (z.cast_unsigned() >> 31).cast_signed()
}

/// `RandomSupport.upgradeSeedTo128bit`: the two halves for a 64-bit seed.
fn upgrade_seed(seed: i64) -> (i64, i64) {
    let l = seed ^ SILVER_RATIO_64;
    let m = l.wrapping_add(GOLDEN_RATIO_64);
    (mix_stafford13(l), mix_stafford13(m))
}

/// `RandomSupport.seedFromHashOf`: the MD5 of the name as two big-endian longs.
fn seed_with_hash_of(name: &str) -> (i64, i64) {
    let digest = Md5::digest(name.as_bytes());
    let half = |at: usize| {
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(digest.get(at..at + 8).unwrap_or(&[0; 8]));
        i64::from_be_bytes(bytes)
    };
    (half(0), half(8))
}

/// `XoroshiroRandomSource`.
#[derive(Clone, Debug)]
pub struct XoroshiroRandom {
    lo: i64,
    hi: i64,
    gaussian: Option<f64>,
}

impl XoroshiroRandom {
    /// `new XoroshiroRandomSource(seed)`.
    #[must_use]
    pub fn new(seed: i64) -> Self {
        let (lo, hi) = upgrade_seed(seed);
        Self::from_halves(lo, hi)
    }

    /// `new XoroshiroRandomSource(lo, hi)`: a zero state becomes vanilla's fixed state.
    #[must_use]
    pub fn from_halves(lo: i64, hi: i64) -> Self {
        let (lo, hi) = if lo | hi == 0 {
            (GOLDEN_RATIO_64, SILVER_RATIO_64)
        } else {
            (lo, hi)
        };
        Self {
            lo,
            hi,
            gaussian: None,
        }
    }

    /// `Xoroshiro128PlusPlus.nextLong()`.
    fn step(&mut self) -> i64 {
        let (l, m) = (self.lo, self.hi);
        let n = l.wrapping_add(m).rotate_left(17).wrapping_add(l);
        let m = m ^ l;
        self.lo = l.rotate_left(49) ^ m ^ (m << 21);
        self.hi = m.rotate_left(28);
        n
    }

    /// `nextBits(bits)`.
    fn next_bits(&mut self, bits: u32) -> i64 {
        (self.step().cast_unsigned() >> (64 - bits)).cast_signed()
    }
}

impl RandomSource for XoroshiroRandom {
    type Factory = XoroshiroFactory;

    fn next_int(&mut self) -> i32 {
        java::l2i(self.step())
    }

    fn next_int_bounded(&mut self, bound: i32) -> i32 {
        if bound <= 0 {
            return 0;
        }
        let bound_u = bound.cast_unsigned();
        let mut l = u64::from(self.next_int().cast_unsigned());
        let mut m = l * u64::from(bound_u);
        let mut n = m & 0xFFFF_FFFF;
        if n < u64::from(bound_u) {
            let threshold = u64::from((!bound_u).wrapping_add(1) % bound_u);
            while n < threshold {
                l = u64::from(self.next_int().cast_unsigned());
                m = l * u64::from(bound_u);
                n = m & 0xFFFF_FFFF;
            }
        }
        (m >> 32) as i32
    }

    fn next_long(&mut self) -> i64 {
        self.step()
    }

    fn next_boolean(&mut self) -> bool {
        self.step() & 1 != 0
    }

    fn next_float(&mut self) -> f32 {
        java::l2f(self.next_bits(24)) * 5.960_464_5e-8
    }

    fn next_double(&mut self) -> f64 {
        java::l2d(self.next_bits(53)) * 1.110_223_024_625_156_5e-16
    }

    fn next_gaussian(&mut self) -> f64 {
        let mut cache = self.gaussian.take();
        let value = next_gaussian(&mut cache, || self.next_double());
        self.gaussian = cache;
        value
    }

    fn set_seed(&mut self, seed: i64) {
        *self = Self::new(seed);
    }

    fn fork(&mut self) -> Self {
        let lo = self.step();
        let hi = self.step();
        Self::from_halves(lo, hi)
    }

    fn fork_positional(&mut self) -> XoroshiroFactory {
        let lo = self.step();
        let hi = self.step();
        XoroshiroFactory { lo, hi }
    }

    fn consume_count(&mut self, count: usize) {
        for _ in 0..count {
            self.step();
        }
    }
}

/// `XoroshiroPositionalRandomFactory`.
#[derive(Clone, Copy, Debug)]
pub struct XoroshiroFactory {
    lo: i64,
    hi: i64,
}

impl XoroshiroFactory {
    /// A factory from the two halves of its seed.
    #[must_use]
    pub fn new(lo: i64, hi: i64) -> Self {
        Self { lo, hi }
    }
}

impl PositionalFactory for XoroshiroFactory {
    type Source = XoroshiroRandom;

    fn at(&self, x: i32, y: i32, z: i32) -> XoroshiroRandom {
        XoroshiroRandom::from_halves(get_seed(x, y, z) ^ self.lo, self.hi)
    }

    fn with_hash_of(&self, name: &str) -> XoroshiroRandom {
        let (lo, hi) = seed_with_hash_of(name);
        XoroshiroRandom::from_halves(lo ^ self.lo, hi ^ self.hi)
    }

    fn with_seed(&self, seed: i64) -> XoroshiroRandom {
        XoroshiroRandom::from_halves(seed ^ self.lo, seed ^ self.hi)
    }
}
