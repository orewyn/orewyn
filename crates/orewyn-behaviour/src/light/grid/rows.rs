//! The blocks of a chunk section, a row of 16 along `x` at a time.
//!
//! Each row becomes four masks of 16 bits in one word, one mask for each of the [`flag`] bits.
//! Nearly every chunk section stores its blocks as 4 bit palette indices, so that one word of
//! the storage is one row. A row of one block, which most rows of stone and of air are, costs
//! one comparison; any other row is read two blocks at a time from a table.
//!
//! [`flag`]: super::flag

use crate::vanilla::light::bits::{ONES, gather_bits};
use crate::vanilla::light::props::LightProps;

/// The index that all 16 blocks of a row have, if they have the same.
fn uniform(word: u64) -> Option<usize> {
    let first = word & 15;
    (word == first * ONES).then_some(first as usize)
}

/// How the blocks of a chunk section are held, lowest `y` first, then by `z`, then by `x`.
pub enum Cells<'a> {
    /// The words of a container with 4 bit entries: one word for each row.
    Nibbles(&'a [u64; 256]),
    /// One index for each block.
    Indices(&'a [u32; 4096]),
}

/// The four masks of a class, its flags spread to bits 0, 16, 32 and 48.
fn lanes_of(props: &LightProps, class: u16) -> u64 {
    let flags = u64::from(props.flags(class));
    (flags & 1) | (flags & 2) << 15 | (flags & 4) << 30 | (flags & 8) << 45
}

/// Bit `x` is set when nibble `x` of `word` is `index`.
fn nibbles_equal(word: u64, index: usize) -> u64 {
    let differ = word ^ ((index as u64 & 15) * ONES);
    let any = differ | differ >> 1 | differ >> 2 | differ >> 3;
    gather_bits(!any & ONES)
}

impl Cells<'_> {
    /// The masks of each row, for blocks that are indices into `classes`.
    pub fn lane_rows(&self, props: &LightProps, classes: &[u16]) -> [u64; 256] {
        let lanes: Vec<u64> = classes.iter().map(|c| lanes_of(props, *c)).collect();
        match self {
            Self::Nibbles(words) => {
                let mut one = [0u64; 16];
                for (slot, lane) in one.iter_mut().zip(&lanes) {
                    *slot = *lane;
                }
                // The masks of the two blocks of a byte, made when the first mixed row needs
                // them. Finding the blocks of each index in turn was measured: it is slower.
                let mut two: Option<[u64; 256]> = None;
                std::array::from_fn(|r| {
                    if let Some(index) = uniform(words[r]) {
                        return one[index] * 0xFFFF;
                    }
                    let two = two.get_or_insert_with(|| {
                        std::array::from_fn(|byte| one[byte & 15] | one[byte >> 4] << 1)
                    });
                    let bytes = words[r].to_le_bytes().into_iter().enumerate();
                    bytes.fold(0, |acc, (i, byte)| acc | two[usize::from(byte)] << (2 * i))
                })
            }
            Self::Indices(indices) => std::array::from_fn(|r| {
                (0..16).fold(0, |acc, x| {
                    let lane = lanes.get(indices[r * 16 + x] as usize);
                    acc | lane.copied().unwrap_or(0) << x
                })
            }),
        }
    }

    /// Calls `f` with the row and `x` of each block that has `index`.
    pub fn for_each(&self, index: usize, mut f: impl FnMut(usize, usize)) {
        for r in 0..256 {
            let mut found = match self {
                Self::Nibbles(words) => nibbles_equal(words[r], index),
                Self::Indices(indices) => (0..16).fold(0, |m, x| {
                    m | u64::from(indices[r * 16 + x] as usize == index) << x
                }),
            };
            while found != 0 {
                f(r, found.trailing_zeros() as usize);
                found &= found - 1;
            }
        }
    }
}
