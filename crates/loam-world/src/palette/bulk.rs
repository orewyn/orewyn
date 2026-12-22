//! Reading a whole container at once, a palette entry at a time where it has a palette.

use crate::prelude::*;
use alloc::collections::BTreeMap;

use super::{PalettedContainer, WireView};
use crate::bits::unpack;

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

    /// The values in the order of the first entry that holds each, and for each entry the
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
