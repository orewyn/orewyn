//! Paletted containers as chunk NBT stores them: a palette and packed indices.

use crate::wire::{Nbt, NbtCompound};
use orewyn_shared::world::palette::from_wire;
use orewyn_shared::world::{BitStorage, PalettedContainer, Strategy, pack, unpack};

use super::registries::block_state;
use super::stream::bits_for;
use super::{Registries, bad};
use crate::error::AnvilError;

/// The most entries of an indirect palette.
const MAX_PALETTE: usize = 256;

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

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests fail loudly")]
mod tests;
