//! Paletted containers: a single value, an indirect palette, or global IDs.
//!
//! The rules follow vanilla, so the edge can copy a container to the wire as it is.

use alloc::sync::Arc;

use crate::world::bits::{BitStorage, unpack};
use crate::world::prelude::*;
mod bulk;
mod count;
mod first_seen;
mod memory;
mod strategy;
mod wire;

use strategy::Config;
pub use strategy::{PaletteKind, Strategy, ceil_log2};
pub use wire::{WireView, direct_from_words, from_wire};

/// What a container holds now. A palette has no lookup table beside it. It has at most 256
/// entries. To look through it costs less than the table did in every loaded chunk section
/// ([ADR-0186](../../../../docs/adr/ADR-0186-tables-are-shared-and-chunks-are-packed.md)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Repr {
    Single(u32),
    Indirect(Arc<Indirect>),
    Direct(Arc<BitStorage>),
}

/// A palette and the storage of the indexes into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Indirect {
    pub(crate) kind: PaletteKind,
    pub(crate) palette: Vec<u32>,
    pub(crate) storage: BitStorage,
}

impl Repr {
    pub(crate) fn indirect(kind: PaletteKind, palette: Vec<u32>, storage: BitStorage) -> Self {
        Self::Indirect(Arc::new(Indirect {
            kind,
            palette,
            storage,
        }))
    }

    pub(crate) fn direct(storage: BitStorage) -> Self {
        Self::Direct(Arc::new(storage))
    }
}

/// 4096 block states or 4096 biomes, stored as vanilla does. A clone shares the palette and
/// the storage. The first write to a shared one copies them.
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
            Repr::Indirect(inner) => inner.kind,
            Repr::Direct(_) => PaletteKind::Global,
        }
    }

    /// The value at `index`, or 0 outside the container.
    #[must_use]
    #[expect(clippy::inline_always, reason = "every block read goes through here")]
    #[inline(always)]
    pub fn get(&self, index: usize) -> u32 {
        if index >= self.len() {
            return 0;
        }
        match &self.repr {
            Repr::Single(v) => *v,
            Repr::Indirect(inner) => inner
                .palette
                .get(inner.storage.get(index) as usize)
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
            Repr::Indirect(inner) => Arc::make_mut(inner).storage.set(index, slot),
            Repr::Direct(storage) => Arc::make_mut(storage).set(index, slot),
        }
        old
    }

    /// Drops the palette entries that no entry uses, and moves to the storage that vanilla's rules
    /// give for the values that are left. A container that was filled with one value over another
    /// becomes a single value again. A generator writes into a container that starts with air or a
    /// default biome. That value stays in the palette when nothing has it. Before chunks were
    /// packed, every chunk section of the overworld kept 512 bytes or more of biomes. Every section
    /// of a single block state kept 2 KiB.
    pub fn pack(&mut self) {
        let Repr::Indirect(inner) = &self.repr else {
            return;
        };
        let Indirect {
            palette, storage, ..
        } = &**inner;
        let mut entries = [0u32; 4096];
        let len = self.len().min(entries.len());
        let (entries, _) = entries.split_at_mut(len);
        unpack(storage.bits(), storage.words(), entries);
        // No branch for each entry: most containers are packed already, and all are read.
        let mut used = [false; 256];
        for slot in &*entries {
            if let Some(seen) = used.get_mut((*slot & 255) as usize) {
                *seen = true;
            }
        }
        if used.iter().take(palette.len()).all(|seen| *seen) {
            return;
        }
        for entry in &mut *entries {
            *entry = palette.get(*entry as usize).copied().unwrap_or(0);
        }
        let first = entries.first().copied().unwrap_or(0);
        let mut packed = Self::filled(self.strategy, first);
        packed.set_all(entries);
        *self = packed;
    }

    /// The value to store for `value`: a palette index, or the global ID. Grows the palette,
    /// and moves to bigger storage when the palette is full, as vanilla does.
    fn slot_of(&mut self, value: u32) -> u32 {
        loop {
            match &self.repr {
                Repr::Direct(_) => return value,
                Repr::Single(v) if *v == value => return 0,
                Repr::Indirect(inner) => {
                    if let Some(i) = slot_in(&inner.palette, value) {
                        return i;
                    }
                    if inner.palette.len() < capacity(&self.repr) {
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
            Repr::Indirect(inner) => Arc::unwrap_or_clone(inner).palette,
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
                Repr::indirect(kind, palette, storage)
            }
            Config::Direct { bits } => Repr::direct(BitStorage::packed(bits, &values)),
        };
    }
}

fn capacity(repr: &Repr) -> usize {
    match repr {
        Repr::Indirect(inner) => 1usize << inner.storage.bits(),
        _ => 1,
    }
}

fn bits_now(repr: &Repr) -> u8 {
    match repr {
        Repr::Single(_) => 0,
        Repr::Indirect(inner) => inner.storage.bits(),
        Repr::Direct(storage) => storage.bits(),
    }
}

/// The first slot of `value` in a palette.
fn slot_in(palette: &[u32], value: u32) -> Option<u32> {
    let slot = palette.iter().position(|v| *v == value)?;
    u32::try_from(slot).ok()
}

fn push(repr: &mut Repr, value: u32) -> u32 {
    if let Repr::Indirect(inner) = repr {
        let palette = &mut Arc::make_mut(inner).palette;
        let slot = u32::try_from(palette.len()).unwrap_or(0);
        palette.push(value);
        slot
    } else {
        0
    }
}
