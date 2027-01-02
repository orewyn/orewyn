//! The blocks of a chunk section, a row of 16 along `x` at a time.
//!
//! Each row becomes one mask of 16 bits for each of the [`flag`] bits. Nearly every chunk
//! section stores its blocks as 4 bit palette indices, so that one word of the storage is one
//! row. Palette entries with the same flags are looked for together, and an entry without
//! flags, which most kinds of stone are, is not looked for at all.
//!
//! [`flag`]: super::flag

use crate::vanilla::light::bits::{gather_bits, nibbles_equal};

/// How the blocks of a chunk section are held, lowest `y` first, then by `z`, then by `x`.
pub enum Cells<'a> {
    /// The words of a container with 4 bit entries: one word for each row.
    Nibbles(&'a [u64; 256]),
    /// One index for each block.
    Indices(&'a [u32; 4096]),
}

/// The number of [`flag`](super::flag) bits.
pub const FLAGS: usize = 4;

/// The masks of the rows of a chunk section: `rows[f][r]` has bit `x` set when block `x` of row
/// `r` has flag bit `f`.
pub struct RowMasks {
    pub rows: [[u16; 256]; FLAGS],
    /// The flag bits that some block has; the masks of every other one are zero.
    pub used: u8,
}

impl RowMasks {
    /// Sets the blocks of `members` in the masks of each bit of `flags`.
    fn add(&mut self, flags: u8, members: &[u16; 256]) {
        self.used |= flags;
        for (f, rows) in self.rows.iter_mut().enumerate() {
            if flags >> f & 1 == 1 {
                for (row, found) in rows.iter_mut().zip(members) {
                    *row |= found;
                }
            }
        }
    }
}

/// The masks of each row of blocks that are words of 4 bit indices, where index `i` has the
/// flags `flags[i]`.
fn nibble_masks(words: &[u64; 256], flags: &[u8], masks: &mut RowMasks) {
    let mut left = flags
        .iter()
        .take(16)
        .enumerate()
        .fold(0u16, |m, (i, f)| m | u16::from(*f != 0) << i);
    while left != 0 {
        let same = flags[left.trailing_zeros() as usize];
        let mut found = [0u64; 256];
        for (index, _) in flags
            .iter()
            .take(16)
            .enumerate()
            .filter(|(_, f)| **f == same)
        {
            left &= !(1 << index);
            for (found, word) in found.iter_mut().zip(words) {
                *found |= nibbles_equal(*word, index);
            }
        }
        masks.add(
            same,
            &found.map(|nibbles| (gather_bits(nibbles) & 0xFFFF) as u16),
        );
    }
}

/// The masks of each row of blocks that are one index each. The four bits of a block go to
/// four lanes of one word, without a branch: air and stone alternate too often to be guessed.
fn block_masks(indices: &[u32; 4096], flags: &[u8], masks: &mut RowMasks) {
    let lanes: Vec<u64> = flags
        .iter()
        .map(|f| {
            let f = u64::from(*f);
            (f & 1) | (f & 2) << 15 | (f & 4) << 30 | (f & 8) << 45
        })
        .collect();
    masks.used |= flags.iter().fold(0, |used, f| used | f);
    for (r, row) in indices.as_chunks::<16>().0.iter().enumerate() {
        let found = row.iter().enumerate().fold(0, |found, (x, index)| {
            found | lanes.get(*index as usize).copied().unwrap_or(0) << x
        });
        for (f, rows) in masks.rows.iter_mut().enumerate() {
            rows[r] = (found >> (16 * f) & 0xFFFF) as u16;
        }
    }
}

impl Cells<'_> {
    /// The masks of each row, for blocks that are indices into `flags`.
    pub fn masks(&self, flags: &[u8]) -> RowMasks {
        let mut masks = RowMasks {
            rows: [[0; 256]; FLAGS],
            used: 0,
        };
        match self {
            Self::Nibbles(words) => nibble_masks(words, flags, &mut masks),
            Self::Indices(indices) => block_masks(indices, flags, &mut masks),
        }
        masks
    }

    /// Calls `f` with the row and `x` of each block that has `index`.
    pub fn for_each(&self, index: usize, mut f: impl FnMut(usize, usize)) {
        for r in 0..256 {
            let mut found = match self {
                Self::Nibbles(words) => gather_bits(nibbles_equal(words[r], index)),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_of_indices_give_the_masks_that_the_blocks_give_one_by_one() {
        // Indices 0 and 3 share their flags, and 1 and 4 have none.
        let flags = [9, 0, 2, 9, 0, 4];
        let indices: [u32; 4096] =
            std::array::from_fn(|i| u32::try_from(i * 7 % 11 % 6).unwrap_or(0));
        let words: [u64; 256] = std::array::from_fn(|r| {
            (0..16).fold(0, |word, x| {
                word | u64::from(indices[r * 16 + x]) << (4 * x)
            })
        });
        let packed = Cells::Nibbles(&words).masks(&flags);
        let plain = Cells::Indices(&indices).masks(&flags);
        assert_eq!(packed.used, 15);
        assert_eq!(packed.used, plain.used);
        assert_eq!(packed.rows, plain.rows);
        for (r, row) in indices.as_chunks::<16>().0.iter().enumerate() {
            for (x, index) in row.iter().enumerate() {
                let got = (0..FLAGS).fold(0, |m, f| m | (packed.rows[f][r] >> x & 1) << f);
                assert_eq!(got, u16::from(flags[*index as usize]), "{r} {x}");
            }
        }
    }
}
