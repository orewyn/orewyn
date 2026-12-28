//! A container as the edge copies it to the wire, and the way back.

use super::count::any_from;
use super::strategy::Config;
use super::{PalettedContainer, Repr, Strategy};
use crate::world::bits::BitStorage;
use crate::world::error::WorldError;
use crate::world::prelude::*;

/// The parts of a container that go on the wire, borrowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireView<'a> {
    /// Every entry has this value. No words follow.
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
/// Fails if the parts do not fit the strategy. This is a wrong bit count or word count, a palette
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
            // A full palette has a value for every index.
            let past = palette.len() as u64;
            if past < 1 << bits && any_from(bits, storage.words(), strategy.size(), past) {
                return Err(bad("an entry indexes outside the palette"));
            }
            Repr::Indirect {
                kind,
                palette,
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
