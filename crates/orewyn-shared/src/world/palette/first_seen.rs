//! Reading a whole container at once.

use crate::world::prelude::*;
use alloc::collections::BTreeMap;

use super::{PalettedContainer, WireView};
use crate::world::bits::unpack;

impl PalettedContainer {
    /// All 4096 entries of a block container at once, which costs less than a [`Self::get`]
    /// for each.
    #[must_use]
    pub fn values(&self) -> [u32; 4096] {
        let mut entries = [0u32; 4096];
        match self.wire() {
            WireView::Single(v) => entries.fill(v),
            WireView::Indirect {
                bits,
                palette,
                words,
            } => {
                unpack(bits, words, &mut entries);
                for entry in &mut entries {
                    *entry = palette.get(*entry as usize).copied().unwrap_or(0);
                }
            }
            WireView::Direct { bits, words } => unpack(bits, words, &mut entries),
        }
        entries
    }

    /// The values in the order of the first entry that holds each. For each entry it also gives the
    /// position of its value in that list: the form that vanilla writes to disk.
    #[must_use]
    pub fn first_seen(&self) -> (Vec<u32>, [u32; 4096]) {
        let mut entries = [0u32; 4096];
        let mut values: Vec<u32> = Vec::new();
        match self.wire() {
            WireView::Single(v) => values.push(v),
            WireView::Indirect {
                bits,
                palette,
                words,
            } => {
                unpack(bits, words, &mut entries);
                // The new position of each palette index, once it has been seen.
                let mut moved = [u32::MAX; 256];
                for entry in &mut entries {
                    let old = (*entry & 255) as usize;
                    if moved[old] == u32::MAX {
                        let value = palette.get(old).copied().unwrap_or(0);
                        moved[old] = position_or_push(&mut values, value);
                    }
                    *entry = moved[old];
                }
            }
            WireView::Direct { bits, words } => {
                unpack(bits, words, &mut entries);
                let mut seen = BTreeMap::new();
                for entry in &mut entries {
                    *entry = *seen.entry(*entry).or_insert_with(|| {
                        values.push(*entry);
                        u32::try_from(values.len() - 1).unwrap_or(0)
                    });
                }
            }
        }
        (values, entries)
    }
}

/// The position of `value` in `values`, which it joins if it is new.
fn position_or_push(values: &mut Vec<u32>, value: u32) -> u32 {
    let at = values.iter().position(|v| *v == value).unwrap_or_else(|| {
        values.push(value);
        values.len() - 1
    });
    u32::try_from(at).unwrap_or(0)
}
