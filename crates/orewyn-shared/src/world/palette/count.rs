//! Counting the entries of a container that hold some values, a word of storage at a time.
//!
//! A chunk packet carries the number of blocks and of fluids of each chunk section. Unpacking
//! 4096 entries to count them cost more than everything else in building the packet.

use super::{PalettedContainer, WireView};
use crate::world::bits::unpack;

impl PalettedContainer {
    /// Whether `wanted` accepts a value of the palette. It reads no entries, so it may say yes
    /// for a value that no entry holds any more.
    #[must_use]
    pub fn may_hold(&self, wanted: impl Fn(u32) -> bool) -> bool {
        match self.wire() {
            WireView::Single(v) => wanted(v),
            WireView::Indirect { palette, .. } => palette.iter().any(|v| wanted(*v)),
            WireView::Direct { .. } => self.count(wanted) > 0,
        }
    }

    /// The number of entries whose value `wanted` accepts.
    #[must_use]
    pub fn count(&self, wanted: impl Fn(u32) -> bool) -> usize {
        let len = self.len();
        match self.wire() {
            WireView::Single(v) => usize::from(wanted(v)) * len,
            WireView::Indirect {
                bits,
                palette,
                words,
            } => {
                let indices = (0u64..).zip(palette).filter(|(_, v)| wanted(**v));
                let counts = indices.map(|(index, _)| count_index(bits, words, index, len));
                // A value that is in the palette twice is counted once for each index.
                counts.sum()
            }
            WireView::Direct { bits, words } => {
                let mut values = [0u32; 4096];
                unpack(bits, words, &mut values);
                values.iter().take(len).filter(|v| wanted(**v)).count()
            }
        }
    }
}

/// The number of the first `len` entries of `bits` bits in `words` that are `index`.
fn count_index(bits: u8, words: &[u64], index: u64, len: usize) -> usize {
    let bits = u32::from(bits.clamp(1, 32));
    let in_word = (64 / bits) as usize;
    // Bit 0 of every entry of a word, then all bits of an entry but its highest, then its highest.
    let ones = (0..in_word).fold(0u64, |acc, i| acc | 1 << (bits as usize * i));
    let low = ones * ((1 << (bits - 1)) - 1);
    let high = ones << (bits - 1);
    let wanted = ones.wrapping_mul(index);
    let count = |word: u64, entries: usize| {
        let differ = word ^ wanted;
        // The highest bit of an entry stays clear only where no bit of the entry differs.
        let same = !(((differ & low) + low) | differ) & high;
        let kept = if entries < in_word {
            (1u64 << (bits as usize * entries)) - 1
        } else {
            u64::MAX
        };
        (same & kept).count_ones() as usize
    };
    let whole = len / in_word;
    let whole_words = words.iter().take(whole).map(|w| count(*w, in_word));
    let rest = words.get(whole).map_or(0, |w| count(*w, len % in_word));
    whole_words.sum::<usize>() + rest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Strategy;
    use crate::world::bits::pack;
    use crate::world::prelude::*;

    /// Entries of every width, with every index in turn, counted as one at a time counts them.
    #[test]
    fn a_word_at_a_time_counts_as_one_at_a_time() {
        for bits in 1..=15u8 {
            let mut random = 0x9E37_79B9_u32;
            let entries: Vec<u32> = (0..4096)
                .map(|_| {
                    random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (random >> 16) & ((1 << bits) - 1) & 0x1F
                })
                .collect();
            let words = pack(bits, &entries);
            for index in 0..=(31.min((1u32 << bits) - 1)) {
                let want = entries.iter().filter(|e| **e == index).count();
                assert_eq!(
                    count_index(bits, &words, u64::from(index), 4096),
                    want,
                    "{bits} bits, index {index}"
                );
            }
            // Fewer entries than the words hold: the biomes of a chunk section are 64.
            let want = entries.iter().take(64).filter(|e| **e == 0).count();
            assert_eq!(count_index(bits, &words, 0, 64), want, "{bits} bits");
        }
    }

    /// The palette answers without reading the entries, so a replaced value may still count.
    #[test]
    fn a_palette_may_hold_a_value_that_no_entry_holds_any_more() {
        let strategy = Strategy::Blocks { global_bits: 15 };
        let mut blocks = PalettedContainer::filled(strategy, 1);
        assert!(!blocks.may_hold(|v| v == 2));
        blocks.set(0, 2);
        blocks.set(0, 1);
        assert!(blocks.may_hold(|v| v == 2));
        assert_eq!(blocks.count(|v| v == 2), 0);
    }
}
