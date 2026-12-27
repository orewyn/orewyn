//! Java's `java.util.Random` sequence, for the start cells of small flyers, the rays of
//! explosions and TNT minecarts.

/// The linear congruential generator of `LegacyRandomSource`.
pub(crate) struct JavaRandom(u64);

const MASK: u64 = (1 << 48) - 1;

impl JavaRandom {
    pub(crate) const fn new(seed: u64) -> Self {
        Self((seed ^ 0x5_DEEC_E66D) & MASK)
    }

    #[allow(clippy::cast_possible_truncation, reason = "Java keeps 31 bits")]
    fn bits31(&mut self) -> i32 {
        self.0 = (self.0.wrapping_mul(0x5_DEEC_E66D).wrapping_add(0xB)) & MASK;
        (self.0 >> 17) as i32
    }

    /// The next float.
    #[allow(clippy::cast_precision_loss, reason = "24 bits fit")]
    pub(crate) fn next_float(&mut self) -> f32 {
        (self.bits31() >> 7) as f32 * (1.0 / 16_777_216.0)
    }

    /// The next double.
    #[allow(clippy::cast_precision_loss, reason = "53 bits fit")]
    pub(crate) fn next_double(&mut self) -> f64 {
        let high = i64::from(self.bits31() >> 5);
        let low = i64::from(self.bits31() >> 4);
        ((high << 27) + low) as f64 * (1.0 / 9_007_199_254_740_992.0)
    }

    /// `nextInt(bound)` for a positive `bound`.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the result is below the bound"
    )]
    pub(crate) fn next_int(&mut self, bound: i32) -> i32 {
        let max = bound - 1;
        if bound & max == 0 {
            return ((i64::from(bound) * i64::from(self.bits31())) >> 31) as i32;
        }
        loop {
            let sample = self.bits31();
            let value = sample % bound;
            if sample.wrapping_sub(value).wrapping_add(max) >= 0 {
                return value;
            }
        }
    }
}
