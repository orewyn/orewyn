//! A small seeded generator: `SplitMix64`. One stream for each player.

/// The `SplitMix64` generator.
#[derive(Debug, Clone)]
pub struct SplitMix64(u64);

impl SplitMix64 {
    /// A stream from `seed`.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// The stream of one player: a pure function of the seed of the load and
    /// the player's index.
    #[must_use]
    pub fn for_player(seed: u64, index: u64) -> Self {
        let base = Self::new(seed).next_u64();
        Self::new(base ^ index.wrapping_mul(0xbf58_476d_1ce4_e5b9))
    }

    /// The next number.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number in `0..bound` (0 when `bound` is 0).
    pub fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            0
        } else {
            self.next_u64() % bound
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_outputs_match_the_reference() {
        // The reference values of `SplitMix64` for seed 0.
        let mut r = SplitMix64::new(0);
        assert_eq!(r.next_u64(), 0xe220_a839_7b1d_cdaf);
        assert_eq!(r.next_u64(), 0x6e78_9e6a_a1b9_65f4);
    }

    #[test]
    fn players_have_their_own_streams() {
        let a = SplitMix64::for_player(1, 0).next_u64();
        let b = SplitMix64::for_player(1, 1).next_u64();
        let c = SplitMix64::for_player(2, 0).next_u64();
        assert!(a != b && a != c);
        assert_eq!(a, SplitMix64::for_player(1, 0).next_u64());
    }
}
