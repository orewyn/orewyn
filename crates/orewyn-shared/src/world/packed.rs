//! The packed numbers of `host:blocks/level`: positions, sections and the blocks of a section.

use alloc::vec;
use alloc::vec::Vec;

use super::palette::{PalettedContainer, Repr};
use super::pos::{BlockPos, ChunkPos};

/// The words of the blocks of a section: four states of 16 bits in each.
pub const SECTION_WORDS: usize = 1024;

/// The low `bits` of `v`, read as two's complement.
const fn signed(v: u64, bits: u32) -> i32 {
    let shift = 64 - bits;
    // The low bits are in range of an i32: `bits` is at most 26.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        reason = "at most 26 bits are kept"
    )]
    let out = ((v << shift) as i64 >> shift) as i32;
    out
}

fn pack(BlockPos { x, y, z }: BlockPos, xz: u32, y_bits: u32) -> u64 {
    let part = |v: i32, bits: u32| u64::from(v.cast_unsigned()) & ((1 << bits) - 1);
    part(x, xz) << (xz + y_bits) | part(z, xz) << y_bits | part(y, y_bits)
}

/// A block position in one word.
#[must_use]
pub fn block(at: BlockPos) -> u64 {
    pack(at, 26, 12)
}

/// The block position of [`block`].
#[must_use]
pub const fn block_at(packed: u64) -> BlockPos {
    BlockPos::new(
        signed(packed >> 38, 26),
        signed(packed, 12),
        signed(packed >> 12, 26),
    )
}

/// The section that holds a block, in one word.
#[must_use]
pub fn section_of(BlockPos { x, y, z }: BlockPos) -> u64 {
    pack(BlockPos::new(x >> 4, y >> 4, z >> 4), 22, 20)
}

/// The column of a packed section, and its height in sections.
#[must_use]
pub const fn section_at(packed: u64) -> (ChunkPos, i32) {
    let column = ChunkPos {
        x: signed(packed >> 42, 22),
        z: signed(packed >> 20, 22),
    };
    (column, signed(packed, 20))
}

/// The index of a block within its section.
#[must_use]
pub fn index(BlockPos { x, y, z }: BlockPos) -> usize {
    let part = |v: i32| (v & 15).cast_unsigned() as usize;
    part(y) << 8 | part(z) << 4 | part(x)
}

fn words(values: impl Iterator<Item = u32>) -> Vec<u64> {
    let mut out = vec![0; SECTION_WORDS];
    let mut values = values.map(u64::from);
    for word in &mut out {
        *word = (0..4).fold(0, |word, k| {
            word | (values.next().unwrap_or(0) & 0xffff) << (16 * k)
        });
    }
    out
}

/// The words of a section's blocks, read in one pass over its storage.
#[must_use]
pub fn section_words(blocks: &PalettedContainer) -> Vec<u64> {
    match &blocks.repr {
        Repr::Single(v) => words(core::iter::repeat_n(*v, SECTION_WORDS * 4)),
        Repr::Indirect {
            palette, storage, ..
        } => words(
            storage
                .values()
                .map(|i| palette.get(i as usize).copied().unwrap_or(0)),
        ),
        Repr::Direct(storage) => words(storage.values()),
    }
}

/// The state at an index of a section's words.
#[must_use]
pub fn state(words: &[u64], index: usize) -> u32 {
    let word = words.get(index / 4).copied().unwrap_or_default();
    u32::try_from(word >> (16 * (index % 4)) & 0xffff).unwrap_or_default()
}

/// Puts a state at an index of a section's words.
pub fn set_state(words: &mut [u64], index: usize, state: u32) {
    if let Some(word) = words.get_mut(index / 4) {
        let shift = 16 * (index % 4);
        *word = *word & !(0xffff << shift) | u64::from(state & 0xffff) << shift;
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #[test]
        fn a_position_and_its_section_come_back(
            x in -30_000_000i32..30_000_000,
            y in -2048i32..2048,
            z in -30_000_000i32..30_000_000,
        ) {
            let at = BlockPos::new(x, y, z);
            prop_assert_eq!(block_at(block(at)), at);
            prop_assert_eq!(section_at(section_of(at)), (ChunkPos::of_block(x, z), y >> 4));
        }

        #[test]
        fn a_state_is_set_at_its_index_only(i in 0usize..4096, value in 0u32..65536) {
            let mut words = words(0..4096);
            set_state(&mut words, i, value);
            prop_assert_eq!(state(&words, i), value);
            let other = (i + 1) % 4096;
            prop_assert_eq!(state(&words, other), u32::try_from(other).unwrap_or(0));
        }
    }
}
