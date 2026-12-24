//! Whether a chunk section holds only air, read a word of its storage at a time.

use orewyn_shared::world::{ChunkSection, WireView};

use crate::vanilla::light::props::LightProps;

/// Whether every block of the chunk section is air.
pub fn only_air(props: &LightProps, section: &ChunkSection) -> bool {
    let air = |state: u32| props.get(props.class(state)).air;
    match section.blocks.wire() {
        WireView::Single(v) => air(v),
        WireView::Indirect { palette, .. } if palette.iter().all(|v| air(*v)) => true,
        WireView::Indirect {
            bits,
            palette,
            words,
        } => {
            // A generator leaves the blocks it replaced in the palette: a chunk section of
            // air seldom has a palette of air alone.
            let first = words.first().map_or(0, |w| w & ((1 << bits) - 1));
            let is_air = usize::try_from(first)
                .ok()
                .and_then(|i| palette.get(i))
                .is_some_and(|v| air(*v));
            is_air && (all_are(bits, words, first) || every_block(section, air))
        }
        WireView::Direct { .. } => every_block(section, air),
    }
}

fn every_block(section: &ChunkSection, air: impl Fn(u32) -> bool) -> bool {
    (0..4096).all(|i| air(section.blocks.get(i)))
}

/// Whether all 4096 entries of `bits` bits in `words` are `index`.
fn all_are(bits: u8, words: &[u64], index: u64) -> bool {
    let bits = usize::from(bits.clamp(1, 64));
    let in_word = 64 / bits;
    let word = (0..in_word).fold(0, |acc, i| acc | index << (bits * i));
    let (whole, rest) = (4096 / in_word, 4096 % in_word);
    let last = word & ((1u64 << (rest * bits)) - 1);
    words.len() == whole + usize::from(rest > 0)
        && words.iter().take(whole).all(|w| *w == word)
        && (rest == 0 || words.last() == Some(&last))
}

#[cfg(test)]
mod tests {
    use orewyn_shared::world::pack;

    use super::*;

    #[test]
    fn entries_are_compared_a_word_at_a_time_for_every_width() {
        for bits in 1..=15u8 {
            let index = (1u32 << bits) - 1;
            let mut entries = [index; 4096];
            assert!(
                all_are(bits, &pack(bits, &entries), u64::from(index)),
                "{bits}"
            );
            for at in [0, 2047, 4095] {
                entries[at] = 0;
                assert!(
                    !all_are(bits, &pack(bits, &entries), u64::from(index)),
                    "{bits} {at}"
                );
                entries[at] = index;
            }
        }
    }
}
