//! A chunk that the upgrade from before 26.4 left to generate its biomes again: the
//! vanilla server only moves the 4x4x4 biomes to `noise_biomes` and sets a `retrogen`,
//! and makes the biome of each block when it loads the chunk.

use loam_protocol::{Nbt, NbtCompound};
use loam_world::palette::ceil_log2;
use loam_world::{BitStorage, PalettedContainer, Strategy};

use super::{Registries, bad};
use crate::error::AnvilError;

/// Noise biomes in a chunk section: one for each 4 by 4 by 4 blocks.
const CELLS: usize = 64;

/// The status that a chunk has once its biomes are made, if making them is all that
/// its `retrogen` still asks for.
pub fn finished_status(chunk: &NbtCompound) -> Option<&str> {
    let status = chunk.get("status").and_then(Nbt::as_str)?;
    let retrogen = chunk.get("retrogen").and_then(Nbt::as_compound)?;
    let Some(Nbt::List(rerun)) = retrogen.get("statuses_to_rerun") else {
        return None;
    };
    let only_biomes = matches!(rerun.items(), [s] if s.as_str() == Some("minecraft:biomes"));
    (status == "minecraft:noise_biomes" && only_biomes)
        .then(|| retrogen.get("target_status").and_then(Nbt::as_str))
        .flatten()
}

/// Reads `noise_biomes` and gives each block the biome of its cell.
// ponytail: vanilla moves the borders between cells with a noise of the world seed
// (`BiomeManager`); zoom like that once the load path has the seed and the neighbours.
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
