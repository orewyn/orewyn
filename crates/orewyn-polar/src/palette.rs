//! Paletted containers: Polar packs `ceil(log2(palette length))` bits for each entry, without
//! crossing a 64 bit word. Vanilla, and so the chunk model, uses at least 4 bits for blocks.
//! Words are copied as they are when the widths agree.

use std::collections::BTreeMap;

use orewyn_shared::world::palette::{WireView, ceil_log2, direct_from_words, from_wire};
use orewyn_shared::world::{BitStorage, PalettedContainer, Strategy};

use super::MAX_PALETTE;

const ENTRIES: usize = 4096;

fn bits_of(len: usize) -> u8 {
    ceil_log2(u32::try_from(len).unwrap_or(u32::MAX))
}

/// `words` of `from` bits each as words of `to` bits, with each value passed through `map`.
fn repack(
    words: Vec<u64>,
    from: u8,
    to: u8,
    map: impl Fn(u32) -> Option<u32>,
) -> Result<Vec<u64>, String> {
    let old = BitStorage::from_words(from, ENTRIES, words).map_err(|e| e.to_string())?;
    let mut new = BitStorage::new(to, ENTRIES);
    for i in 0..ENTRIES {
        let value = map(old.get(i)).ok_or("an entry indexes outside the palette")?;
        new.set(i, value);
    }
    Ok(new.words().to_vec())
}

/// A container from the global IDs of a Polar palette and its packed indices. `words` is empty
/// for a palette of one entry.
pub fn build(
    strategy: Strategy,
    ids: Vec<u32>,
    words: Vec<u64>,
) -> Result<PalettedContainer, String> {
    if ids.is_empty() || ids.len() > MAX_PALETTE {
        return Err(format!("a palette of {} entries", ids.len()));
    }
    if let [only] = ids[..] {
        return Ok(PalettedContainer::filled(strategy, only));
    }
    let bits = bits_of(ids.len());
    let target = match strategy {
        Strategy::Blocks { .. } => bits.max(4),
        Strategy::Biomes { .. } => bits,
    };
    if target > 8 {
        let global = strategy.global_bits().max(1);
        let words = repack(words, bits, global, |i| ids.get(i as usize).copied())?;
        return direct_from_words(strategy, words).map_err(|e| e.to_string());
    }
    let words = if target == bits {
        words
    } else {
        repack(words, bits, target, Some)?
    };
    from_wire(strategy, target, ids, words).map_err(|e| e.to_string())
}

/// The Polar palette (global IDs) and packed indices of a container.
pub fn split(container: &PalettedContainer) -> Result<(Vec<u32>, Vec<u64>), String> {
    match container.wire() {
        WireView::Single(value) => Ok((vec![value], Vec::new())),
        WireView::Indirect {
            bits,
            palette,
            words,
        } => {
            let need = bits_of(palette.len());
            let words = match need {
                0 => Vec::new(),
                n if n == bits => words.to_vec(),
                n => repack(words.to_vec(), bits, n, Some)?,
            };
            Ok((palette.to_vec(), words))
        }
        WireView::Direct { .. } => {
            let mut slots = BTreeMap::new();
            let mut palette = Vec::new();
            let mut indices = Vec::with_capacity(ENTRIES);
            for i in 0..ENTRIES {
                let value = container.get(i);
                indices.push(*slots.entry(value).or_insert_with(|| {
                    palette.push(value);
                    u32::try_from(palette.len() - 1).unwrap_or(u32::MAX)
                }));
            }
            if palette.len() == 1 {
                return Ok((palette, Vec::new()));
            }
            let mut storage = BitStorage::new(bits_of(palette.len()), ENTRIES);
            for (i, slot) in indices.into_iter().enumerate() {
                storage.set(i, slot);
            }
            Ok((palette, storage.words().to_vec()))
        }
    }
}

/// The biomes of a section before version 8: one for each 4 by 4 by 4 cell, `x + z * 4 + y * 16`,
/// as words for one for each block.
pub fn biomes_from_cells(len: usize, words: Vec<u64>) -> Result<Vec<u64>, String> {
    let bits = bits_of(len);
    let cells = BitStorage::from_words(bits, 64, words).map_err(|e| e.to_string())?;
    let mut blocks = BitStorage::new(bits, ENTRIES);
    for i in 0..ENTRIES {
        let (x, z, y) = (i & 15, (i >> 4) & 15, i >> 8);
        blocks.set(i, cells.get((x >> 2) | (z >> 2) << 2 | (y >> 2) << 4));
    }
    Ok(blocks.words().to_vec())
}

/// The number of words that hold `entries` entries for a palette of `len`.
pub fn word_count(entries: usize, len: usize) -> usize {
    match bits_of(len) {
        0 => 0,
        bits => entries.div_ceil(64 / usize::from(bits)),
    }
}
