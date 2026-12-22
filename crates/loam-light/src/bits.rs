//! Moving single bits between a mask and the nibbles of a word.

/// Every nibble of a word set to 1.
pub const ONES: u64 = 0x1111_1111_1111_1111;

/// Moves bit `i` of 16 bits to bit `4 * i`.
pub fn spread_bits(bits: u64) -> u64 {
    let v = (bits | bits << 24) & 0x0000_00FF_0000_00FF;
    let v = (v | v << 12) & 0x000F_000F_000F_000F;
    let v = (v | v << 6) & 0x0303_0303_0303_0303;
    (v | v << 3) & ONES
}

/// Moves bit `4 * i` to bit `i`, for a word that only has such bits.
pub fn gather_bits(nibbles: u64) -> u64 {
    let v = (nibbles | nibbles >> 3) & 0x0303_0303_0303_0303;
    let v = (v | v >> 6) & 0x000F_000F_000F_000F;
    let v = (v | v >> 12) & 0x0000_00FF_0000_00FF;
    (v | v >> 24) & 0xFFFF
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gathering_undoes_spreading() {
        for bits in 0..=0xFFFF {
            assert_eq!(gather_bits(spread_bits(bits)), bits);
        }
    }
}
