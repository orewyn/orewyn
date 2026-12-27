//! The draws of `LegacyRandomSource`, which `WorldgenRandom` inherits: each reads the bits that
//! the generator's own `next(bits)` gives.

/// Writes the draws of [`RandomSource`](super::RandomSource) for a generator with a method
/// `next(bits)` and a field `gaussian`.
macro_rules! legacy_draws {
    () => {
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
    };
}

pub(super) use legacy_draws;
