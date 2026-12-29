//! A chunk that the upgrade from before 26.4 left to generate its biomes again: the
//! vanilla server only moves the 4x4x4 biomes to `noise_biomes` and sets a `retrogen`,
//! and makes the biome of each block when it loads the chunk.

use crate::wire::{Nbt, NbtCompound};
use orewyn_shared::world::palette::ceil_log2;
use orewyn_shared::world::{BitStorage, PalettedContainer, Strategy};

use super::{Registries, bad};
use crate::error::AnvilError;

/// Noise biomes in a chunk section: one for each 4 by 4 by 4 blocks.
const CELLS: usize = 64;

/// Reads `noise_biomes` and gives each block the biome of its cell.
/// Storage then zooms the cells with the world seed, as vanilla does.
pub fn read(
    nbt: &NbtCompound,
    strategy: Strategy,
    reg: &Registries,
    what: &str,
) -> Result<PalettedContainer, AnvilError> {
    let palette = match nbt.get("palette") {
        Some(Nbt::List(l)) if !l.items().is_empty() => l.items(),
        _ => return Err(bad(what, "the noise biome palette is missing or empty")),
    };
    let ids = palette
        .iter()
        .map(|entry| reg.biome(entry, what))
        .collect::<Result<Vec<u32>, _>>()?;
    let mut out = PalettedContainer::filled(strategy, ids[0]);
    if ids.len() == 1 {
        return Ok(out);
    }
    let Some(Nbt::LongArray(words)) = nbt.get("data") else {
        return Err(bad(what, "a palette of several entries has no data"));
    };
    let words = words.iter().map(|w| w.cast_unsigned()).collect();
    let bits = ceil_log2(u32::try_from(ids.len()).unwrap_or(u32::MAX));
    let cells = BitStorage::from_words(bits, CELLS, words).map_err(|e| bad(what, e.to_string()))?;
    // Both are ordered y, z, x, with x fastest.
    for i in 0..strategy.size() {
        let (y, z, x) = (i >> 10, (i >> 6) & 3, (i >> 2) & 3);
        let id = ids
            .get(cells.get((y << 4) | (z << 2) | x) as usize)
            .ok_or_else(|| bad(what, "an index is outside the palette"))?;
        out.set(i, *id);
    }
    Ok(out)
}
