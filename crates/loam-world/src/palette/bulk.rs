//! Writing every entry of a container at once, for generators that fill whole chunk sections.

use alloc::collections::BTreeMap;

use super::strategy::Config;
use super::{PaletteKind, PalettedContainer, Repr};
use crate::bits::BitStorage;
use crate::prelude::*;

/// A palette is searched in order up to this length, and through an index above it.
const LINEAR: usize = 16;

/// A palette under construction: the values in the order they were first written.
struct Builder {
    palette: Vec<u32>,
    index: BTreeMap<u32, u32>,
}

impl Builder {
    fn slot(&mut self, value: u32) -> u32 {
        let found = if self.palette.len() <= LINEAR {
            self.palette.iter().position(|v| *v == value)
        } else {
            self.index.get(&value).map(|i| *i as usize)
        };
        if let Some(slot) = found {
            return u32::try_from(slot).unwrap_or(0);
        }
        let slot = u32::try_from(self.palette.len()).unwrap_or(0);
        self.palette.push(value);
        self.index.insert(value, slot);
        slot
    }
}

impl PalettedContainer {
    /// Writes `values` to the entries from 0. The container ends exactly as after
    /// [`Self::set`] for each entry in order (the same palette order and storage), but a
    /// container of one value is built in one pass instead of growing a step at a time.
    pub fn set_all(&mut self, values: &[u32]) {
        let Repr::Single(first) = self.repr else {
            return self.set_each(values);
        };
        if values.len() != self.len() {
            return self.set_each(values);
        }
        if values.iter().all(|v| *v == first) {
            return;
        }
        let mut builder = Builder {
            palette: vec![first],
            index: BTreeMap::from([(first, 0)]),
        };
        let mut slots = Vec::with_capacity(values.len());
        let mut last = (first, 0);
        for value in values {
            if *value != last.0 {
                last = (*value, builder.slot(*value));
            }
            slots.push(last.1);
        }
        self.repr = match self.grown(builder.palette.len()) {
            Some((kind, bits)) => Repr::Indirect {
                kind,
                storage: BitStorage::packed(bits, &slots),
                palette: builder.palette,
                index: builder.index,
            },
            None => Repr::Direct(BitStorage::packed(
                self.strategy.global_bits().max(1),
                values,
            )),
        };
    }

    fn set_each(&mut self, values: &[u32]) {
        for (i, value) in values.iter().enumerate() {
            self.set(i, *value);
        }
    }

    /// The palette kind and bits that a container of one value reaches when its palette grows
    /// to `len` values one at a time; `None` when it ends with global IDs.
    fn grown(&self, len: usize) -> Option<(PaletteKind, u8)> {
        let mut bits = 0;
        loop {
            match self.strategy.config(bits + 1) {
                Config::Indirect { kind, bits: next } => {
                    if len <= 1 << next {
                        return Some((kind, next));
                    }
                    bits = next;
                }
                Config::Single | Config::Direct { .. } => return None,
            }
        }
    }
}
