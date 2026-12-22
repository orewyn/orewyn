//! A container as the edge copies it to the wire, and the way back.

use crate::prelude::*;
use alloc::collections::BTreeMap;

use super::strategy::Config;
use super::{PaletteKind, PalettedContainer, Repr, Strategy};
use crate::bits::{BitStorage, unpack};
use crate::error::WorldError;

/// The parts of a container that go on the wire, borrowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireView<'a> {
    /// Every entry has this value; no words follow.
    Single(u32),
    /// A palette of global IDs, and entries that index it.
    Indirect {
        /// Bits for each entry.
        bits: u8,
        /// Global IDs, in the order that entries index them.
        palette: &'a [u32],
        /// The packed entries.
        words: &'a [u64],
    },
    /// Entries are global IDs.
    Direct {
        /// Bits for each entry.
        bits: u8,
        /// The packed entries.
        words: &'a [u64],
    },
}

impl PalettedContainer {
    /// Calls `f` with each value that the container holds and the number of entries that hold
    /// it, a palette at a time. A value may come more than once.
    pub fn for_each_value(&self, mut f: impl FnMut(u32, u16)) {
        let size = self.len();
        let entries = u16::try_from(size).unwrap_or(u16::MAX);
        match self.wire() {
            WireView::Single(v) => f(v, entries),
            WireView::Indirect {
                bits,
                palette,
                words,
            } => {
                let mut indices = [0u32; 4096];
                unpack(bits, words, &mut indices);
                // An indirect palette has at most 8 bits.
                let mut counts = [0u16; 256];
                for &i in indices.iter().take(size) {
                    counts[(i & 255) as usize] += 1;
                }
                for (&v, &n) in palette.iter().zip(&counts) {
                    if n > 0 {
                        f(v, n);
                    }
                }
            }
            WireView::Direct { bits, words } => {
                let mut values = [0u32; 4096];
                unpack(bits, words, &mut values);
                values.iter().take(size).for_each(|&v| f(v, 1));
            }
        }
    }

    /// The parts that the edge copies to the wire without repacking.
    #[must_use]
    pub fn wire(&self) -> WireView<'_> {
        match &self.repr {
            Repr::Single(v) => WireView::Single(*v),
            Repr::Indirect {
                palette, storage, ..
            } => WireView::Indirect {
                bits: storage.bits(),
                palette,
                words: storage.words(),
            },
            Repr::Direct(storage) => WireView::Direct {
                bits: storage.bits(),
                words: storage.words(),
            },
        }
    }
}

/// Builds a container from wire or disk parts. `bits` is the number of bits for each entry
/// and must be the one that vanilla's rules give for the palette. An empty `palette` with
/// `bits` above the indirect range means the words hold global IDs.
///
/// # Errors
///
/// Fails if the parts do not fit the strategy: a wrong bit count or word count, a palette
/// that is too long, or an entry that indexes outside the palette.
pub fn from_wire(
    strategy: Strategy,
    bits: u8,
    palette: Vec<u32>,
    words: Vec<u64>,
) -> Result<PalettedContainer, WorldError> {
    let bad = |m: &str| WorldError::Invalid(m.to_owned());
    let repr = match strategy.config(bits) {
        Config::Single => match palette.as_slice() {
            [v] if words.is_empty() => Repr::Single(*v),
            _ => {
                return Err(bad(
                    "a single value container has one palette entry and no words",
                ));
            }
        },
        Config::Indirect { kind, bits } => {
            if palette.is_empty() || palette.len() > 1usize << bits {
                return Err(bad("the palette is empty or longer than its bits allow"));
            }
            let storage = BitStorage::from_words(bits, strategy.size(), words)?;
            if (0..strategy.size()).any(|i| storage.get(i) as usize >= palette.len()) {
                return Err(bad("an entry indexes outside the palette"));
            }
            let index = indexed(&palette, kind);
            Repr::Indirect {
                kind,
                palette,
                index,
                storage,
            }
        }
        Config::Direct { bits } => {
            if !palette.is_empty() {
                return Err(bad("a direct container has no palette"));
            }
            Repr::Direct(BitStorage::from_words(bits, strategy.size(), words)?)
        }
    };
    Ok(PalettedContainer { strategy, repr })
}

fn indexed(palette: &[u32], _kind: PaletteKind) -> BTreeMap<u32, u32> {
    let mut index = BTreeMap::new();
    for (i, v) in palette.iter().enumerate() {
        index
            .entry(*v)
            .or_insert_with(|| u32::try_from(i).unwrap_or(0));
    }
    index
}

/// Builds a container whose words hold global IDs, with the global bit count of the strategy.
///
/// # Errors
///
/// Fails if the word count is wrong.
pub fn direct_from_words(
    strategy: Strategy,
    words: Vec<u64>,
) -> Result<PalettedContainer, WorldError> {
    let storage = BitStorage::from_words(strategy.global_bits().max(1), strategy.size(), words)?;
    Ok(PalettedContainer {
        strategy,
        repr: Repr::Direct(storage),
    })
}
