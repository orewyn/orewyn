//! Paletted containers: a single value, an indirect palette, or global IDs.
//!
//! The rules follow vanilla, so the edge can copy a container to the wire as it is.

use crate::world::prelude::*;
mod bulk;
mod count;
mod first_seen;
mod strategy;
mod wire;

use strategy::Config;
pub use strategy::{PaletteKind, Strategy, ceil_log2};
pub use wire::{WireView, direct_from_words, from_wire};

use crate::world::bits::BitStorage;

/// What a container holds now.
///
/// A palette has no lookup table beside it: it has at most 256 entries, and finding a value in
/// it by looking through it costs less than the table did in every loaded chunk section
/// ([ADR-0186](../../../../docs/adr/ADR-0186-tables-are-shared-and-chunks-are-packed.md)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Repr {
    Single(u32),
    Indirect {
        kind: PaletteKind,
        palette: Vec<u32>,
        storage: BitStorage,
    },
    Direct(BitStorage),
}

/// 4096 block states or 4096 biomes, stored as vanilla does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PalettedContainer {
    pub(crate) strategy: Strategy,
    pub(crate) repr: Repr,
}

impl PalettedContainer {
    /// A container where every entry is `value`.
    #[must_use]
    pub fn filled(strategy: Strategy, value: u32) -> Self {
        Self {
            strategy,
            repr: Repr::Single(value),
        }
    }

    /// The strategy.
    #[must_use]
    pub fn strategy(&self) -> Strategy {
        self.strategy
    }

    /// The number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.strategy.size()
    }

    /// Never true: a container always has entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        false
    }

    /// The palette kind in use.
    #[must_use]
    pub fn kind(&self) -> PaletteKind {
        match &self.repr {
            Repr::Single(_) => PaletteKind::Single,
            Repr::Indirect { kind, .. } => *kind,
            Repr::Direct(_) => PaletteKind::Global,
        }
    }

    /// The value at `index`, or 0 outside the container.
    #[must_use]
    pub fn get(&self, index: usize) -> u32 {
        if index >= self.len() {
            return 0;
        }
        match &self.repr {
            Repr::Single(v) => *v,
            Repr::Indirect {
                palette, storage, ..
            } => palette
                .get(storage.get(index) as usize)
                .copied()
                .unwrap_or(0),
            Repr::Direct(storage) => storage.get(index),
        }
    }

    /// Sets the value at `index` and returns the old one. Outside the container it does nothing.
    pub fn set(&mut self, index: usize, value: u32) -> u32 {
        if index >= self.len() {
            return 0;
        }
        let old = self.get(index);
        if old == value {
            return old;
        }
        let slot = self.slot_of(value);
        match &mut self.repr {
            Repr::Single(_) => {}
            Repr::Indirect { storage, .. } | Repr::Direct(storage) => storage.set(index, slot),
        }
        old
    }

    /// Drops the palette entries that no entry uses, and moves to the storage that vanilla's
    /// rules give for the values that are left: a container that was filled with one value over
    /// another becomes a single value again. A generator writes into a container that starts
    /// with air or a default biome, and that value stays in the palette when nothing has it:
    /// before chunks were packed, every chunk section of the overworld kept 512 bytes or more of
    /// biomes, and every one of a single block state 2 KiB.
    pub fn pack(&mut self) {
        let Repr::Indirect {
            palette, storage, ..
        } = &self.repr
        else {
            return;
        };
        let mut used = [false; 256];
        let mut distinct = 0;
        for slot in storage.values() {
            if let Some(seen) = used.get_mut(slot as usize).filter(|seen| !**seen) {
                *seen = true;
                distinct += 1;
            }
        }
        if distinct == palette.len() {
            return;
        }
        let value = |slot: u32| palette.get(slot as usize).copied().unwrap_or(0);
        let mut values = storage.values().map(value);
        let mut packed = Self::filled(self.strategy, values.next().unwrap_or(0));
        for (i, v) in values.enumerate() {
            packed.set(i + 1, v);
        }
        *self = packed;
    }

    /// The value to store for `value`: a palette index, or the global ID. Grows the palette,
    /// and moves to bigger storage when the palette is full, as vanilla does.
    fn slot_of(&mut self, value: u32) -> u32 {
        loop {
            match &self.repr {
                Repr::Direct(_) => return value,
                Repr::Single(v) if *v == value => return 0,
                Repr::Indirect { palette, .. } => {
                    if let Some(i) = slot_in(palette, value) {
                        return i;
                    }
                    if palette.len() < capacity(&self.repr) {
                        return push(&mut self.repr, value);
                    }
                }
                Repr::Single(_) => {}
            }
            self.resize(bits_now(&self.repr) + 1);
        }
    }

    /// Moves to the configuration for `bits`, keeping every value.
    fn resize(&mut self, bits: u8) {
        let values: Vec<u32> = (0..self.len()).map(|i| self.get(i)).collect();
        let old = core::mem::replace(&mut self.repr, Repr::Single(0));
        let palette = match old {
            Repr::Single(v) => vec![v],
            Repr::Indirect { palette, .. } => palette,
            Repr::Direct(_) => Vec::new(),
        };
        self.repr = match self.strategy.config(bits) {
            Config::Single => Repr::Single(values.first().copied().unwrap_or(0)),
            Config::Indirect { kind, bits } => {
                let mut storage = BitStorage::new(bits, values.len());
                // Neighbours are mostly equal, so the slot of the value before is tried first.
                let mut last = (palette.first().copied().unwrap_or(0), 0);
                for (i, v) in values.iter().enumerate() {
                    if *v != last.0 {
                        last = (*v, slot_in(&palette, *v).unwrap_or(0));
                    }
                    storage.set(i, last.1);
                }
                Repr::Indirect {
                    kind,
                    palette,
                    storage,
                }
            }
            Config::Direct { bits } => {
                let mut storage = BitStorage::new(bits, values.len());
                for (i, v) in values.iter().enumerate() {
                    storage.set(i, *v);
                }
                Repr::Direct(storage)
            }
        };
    }
}

fn capacity(repr: &Repr) -> usize {
    match repr {
        Repr::Indirect { storage, .. } => 1usize << storage.bits(),
        _ => 1,
    }
}

fn bits_now(repr: &Repr) -> u8 {
    match repr {
        Repr::Single(_) => 0,
        Repr::Indirect { storage, .. } | Repr::Direct(storage) => storage.bits(),
    }
}

/// The first slot of `value` in a palette.
fn slot_in(palette: &[u32], value: u32) -> Option<u32> {
    let slot = palette.iter().position(|v| *v == value)?;
    u32::try_from(slot).ok()
}

fn push(repr: &mut Repr, value: u32) -> u32 {
    if let Repr::Indirect { palette, .. } = repr {
        let slot = u32::try_from(palette.len()).unwrap_or(0);
        palette.push(value);
        slot
    } else {
        0
    }
}
