//! Paletted containers as chunk NBT stores them: a palette and packed indices.

use crate::wire::{Nbt, NbtCompound, NbtList};
use orewyn_shared::world::palette::{ceil_log2, from_wire};
use orewyn_shared::world::{BitStorage, PalettedContainer, Strategy, pack, unpack};

use super::registries::{block_palette, block_state};
use super::{Registries, bad};
use crate::error::AnvilError;

/// The fewest bits of a block state palette index in chunk NBT.
const MIN_BLOCK_BITS: u8 = 4;

/// The most entries of an indirect palette.
const MAX_PALETTE: usize = 256;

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
            Strategy::Blocks { .. } => block_state(&reg.blocks, entry, what),
            Strategy::Biomes { .. } => reg.biome(entry, what),
        })
        .collect::<Result<Vec<u32>, _>>()?;
    if ids.len() == 1 {
        return Ok(PalettedContainer::filled(strategy, ids[0]));
    }
    let Some(Nbt::LongArray(words)) = nbt.get("data") else {
        return Err(bad(what, "a palette of several entries has no data"));
    };
    let words: Vec<u64> = words.iter().map(|w| w.cast_unsigned()).collect();
    build(strategy, ids, words).map_err(|reason| bad(what, reason))
}

/// The container of a palette and its packed indices. Up to 256 entries are kept as they are,
/// as vanilla keeps them; a longer palette becomes global IDs.
fn build(strategy: Strategy, ids: Vec<u32>, words: Vec<u64>) -> Result<PalettedContainer, String> {
    let bits = bits_for(strategy, ids.len());
    if ids.len() <= MAX_PALETTE {
        return from_wire(strategy, bits, ids, words).map_err(|e| e.to_string());
    }
    let storage =
        BitStorage::from_words(bits, strategy.size(), words).map_err(|e| e.to_string())?;
    let mut entries = [0u32; 4096];
    unpack(bits, storage.words(), &mut entries);
    for entry in &mut entries {
        *entry = *ids
            .get(*entry as usize)
            .ok_or("an index is outside the palette")?;
    }
    let global = strategy.global_bits();
    from_wire(strategy, global, Vec::new(), pack(global, &entries)).map_err(|e| e.to_string())
}

/// Writes a container as `{palette, data}`. The palette lists the values in
/// the order of their first entry, so the same container gives the same bytes.
pub fn write(container: &PalettedContainer, reg: &Registries) -> Result<NbtCompound, AnvilError> {
    let strategy = container.strategy();
    let (palette, entries) = container.first_seen();
    let entries_nbt = match strategy {
        Strategy::Blocks { .. } => block_palette(&reg.blocks, &palette)?,
        Strategy::Biomes { .. } => palette
            .iter()
            .map(|id| reg.biome_nbt(*id))
            .collect::<Result<Vec<Nbt>, _>>()?,
    };
    let list = NbtList::new(entries_nbt).map_err(|e| bad("a palette", e.to_string()))?;
    let mut out = NbtCompound::new().with("palette", Nbt::List(list));
    if palette.len() > 1 {
        let words = pack(bits_for(strategy, palette.len()), &entries);
        let words = words.into_iter().map(u64::cast_signed).collect();
        out.insert("data", Nbt::LongArray(words));
    }
    Ok(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests fail loudly")]
mod tests;
