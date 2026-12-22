//! Paletted containers as chunk NBT stores them: a palette and packed indices.

use std::collections::BTreeMap;

use loam_protocol::{Nbt, NbtCompound, NbtList};
use loam_world::palette::ceil_log2;
use loam_world::{BitStorage, PaletteKind, PalettedContainer, Strategy};

use super::{Registries, bad};
use crate::anvil::error::AnvilError;

/// The fewest bits of a block state palette index in chunk NBT.
const MIN_BLOCK_BITS: u8 = 4;

/// Bits for each index of a palette of `len` entries.
fn bits_for(strategy: Strategy, len: usize) -> u8 {
    let bits = ceil_log2(u32::try_from(len).unwrap_or(u32::MAX));
    match strategy {
        Strategy::Blocks { .. } => bits.max(MIN_BLOCK_BITS),
        Strategy::Biomes { .. } => bits.max(1),
    }
}

/// Reads `{palette, data}` into a container of `strategy`.
pub fn read(
    nbt: &NbtCompound,
    strategy: Strategy,
    reg: &Registries,
    what: &str,
) -> Result<PalettedContainer, AnvilError> {
    let palette = match nbt.get("palette") {
        Some(Nbt::List(l)) if !l.items().is_empty() => l.items(),
        _ => return Err(bad(what, "the palette is missing or empty")),
    };
    let ids = palette
        .iter()
        .map(|entry| match strategy {
            Strategy::Blocks { .. } => reg.block_state(entry, what),
            Strategy::Biomes { .. } => reg.biome(entry, what),
        })
        .collect::<Result<Vec<u32>, _>>()?;
    let mut out = PalettedContainer::filled(strategy, ids[0]);
    if ids.len() == 1 {
        return Ok(out);
    }
    let Some(Nbt::LongArray(words)) = nbt.get("data") else {
        return Err(bad(what, "a palette of several entries has no data"));
    };
    let words = words.iter().map(|w| w.cast_unsigned()).collect();
    let storage = BitStorage::from_words(bits_for(strategy, ids.len()), strategy.size(), words)
        .map_err(|e| bad(what, e.to_string()))?;
    for i in 0..strategy.size() {
        let id = ids
            .get(storage.get(i) as usize)
            .ok_or_else(|| bad(what, "an index is outside the palette"))?;
        out.set(i, *id);
    }
    Ok(out)
}

/// Writes a container as `{palette, data}`. The palette lists the values in
/// the order of their first entry, so the same container gives the same bytes.
pub fn write(container: &PalettedContainer, reg: &Registries) -> Result<NbtCompound, AnvilError> {
    let strategy = container.strategy();
    // Most chunk sections hold one value: they need no walk over their 4096 entries.
    let size = match container.kind() {
        PaletteKind::Single => 1,
        _ => strategy.size(),
    };
    let mut slot_of: BTreeMap<u32, usize> = BTreeMap::new();
    let mut palette: Vec<u32> = Vec::new();
    let mut indices = Vec::with_capacity(size);
    for i in 0..size {
        let value = container.get(i);
        let slot = *slot_of.entry(value).or_insert_with(|| {
            palette.push(value);
            palette.len() - 1
        });
        indices.push(slot);
    }
    let entries = match strategy {
        Strategy::Blocks { .. } => reg.block_palette(&palette)?,
        Strategy::Biomes { .. } => palette
            .iter()
            .map(|id| reg.biome_nbt(*id))
            .collect::<Result<Vec<Nbt>, _>>()?,
    };
    let list = NbtList::new(entries).map_err(|e| bad("a palette", e.to_string()))?;
    let mut out = NbtCompound::new().with("palette", Nbt::List(list));
    if palette.len() > 1 {
        let mut storage = BitStorage::new(bits_for(strategy, palette.len()), strategy.size());
        for (i, slot) in indices.into_iter().enumerate() {
            storage.set(i, u32::try_from(slot).unwrap_or(0));
        }
        let words = storage.words().iter().map(|w| w.cast_signed()).collect();
        out.insert("data", Nbt::LongArray(words));
    }
    Ok(out)
}
