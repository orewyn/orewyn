//! The parts of the file that hold names, not yet IDs, and how each is read.

use crate::protocol::{Decode as _, NbtCompound, read_len, read_str, take};
use orewyn_shared::world::{BlockPos, Chunk, ChunkPos, SectionLight};

use super::{HEIGHTMAPS, MAX_CONTENT, MAX_PALETTE, MAX_STRING, light, palette};

#[allow(
    clippy::needless_pass_by_value,
    reason = "the form that `map_err` takes"
)]
pub(super) fn text(e: impl ToString) -> String {
    e.to_string()
}

pub(super) fn byte(input: &mut &[u8]) -> Result<u8, String> {
    Ok(take(input, 1).map_err(text)?[0])
}

pub(super) fn int(input: &mut &[u8]) -> Result<i32, String> {
    let bytes = take(input, 4).map_err(text)?;
    Ok(i32::from_be_bytes(bytes.try_into().map_err(text)?))
}

/// A length of at most `max` items of at least `size` bytes each.
pub(super) fn length(
    input: &mut &[u8],
    max: usize,
    size: usize,
    what: &'static str,
) -> Result<usize, String> {
    read_len(input, max, size, what).map_err(text)
}

pub(super) fn blob(input: &mut &[u8], what: &'static str) -> Result<Vec<u8>, String> {
    let len = length(input, MAX_CONTENT, 1, what)?;
    Ok(take(input, len).map_err(text)?.to_vec())
}

/// A long array of exactly `count` words.
fn longs(input: &mut &[u8], count: usize) -> Result<Vec<u64>, String> {
    let len = length(input, count, 8, "long array")?;
    if len != count {
        return Err(format!("{len} words where {count} belong"));
    }
    let bytes = take(input, len * 8).map_err(text)?;
    Ok(bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|w| u64::from_be_bytes(*w))
        .collect())
}

/// A palette and its packed entries, still as names.
pub(super) struct Names {
    pub names: Vec<String>,
    pub words: Vec<u64>,
}

pub(super) struct RawSection {
    pub blocks: Names,
    pub biomes: Names,
    pub light: (SectionLight, SectionLight),
}

/// A block entity as the file has it.
pub(super) struct RawEntity {
    pub pos: BlockPos,
    pub id: Option<String>,
    pub nbt: NbtCompound,
}

/// A chunk before names become IDs, so that the upgrader can change them.
pub(super) struct RawChunk {
    /// `None` for an empty section.
    pub sections: Vec<Option<RawSection>>,
    pub entities: Vec<RawEntity>,
}

fn names(input: &mut &[u8], entries: usize) -> Result<Names, String> {
    let len = length(input, MAX_PALETTE, 1, "palette")?;
    let names = (0..len)
        .map(|_| read_str(input, MAX_STRING).map_err(text))
        .collect::<Result<Vec<_>, _>>()?;
    let words = if len > 1 {
        longs(input, palette::word_count(entries, len))?
    } else {
        Vec::new()
    };
    Ok(Names { names, words })
}

pub(super) fn section(input: &mut &[u8], version: i16) -> Result<Option<RawSection>, String> {
    if byte(input)? != 0 {
        return Ok(None);
    }
    let mut blocks = names(input, 4096)?;
    if version <= 5 {
        for name in &mut blocks.names {
            let id = name.split('[').next().unwrap_or("");
            if id == "grass" || id == "minecraft:grass" {
                "minecraft:short_grass".clone_into(name);
            }
        }
    }
    let cells = version < 8;
    let mut biomes = names(input, if cells { 64 } else { 4096 })?;
    if cells && biomes.names.len() > 1 {
        biomes.words = palette::biomes_from_cells(biomes.names.len(), biomes.words)?;
    }
    let light = if version > 0 {
        light::read(input, version)?
    } else {
        (SectionLight::Unlit, SectionLight::Unlit)
    };
    Ok(Some(RawSection {
        blocks,
        biomes,
        light,
    }))
}

/// A block entity of the chunk at `chunk`.
pub(super) fn entity(
    input: &mut &[u8],
    version: i16,
    chunk: ChunkPos,
) -> Result<RawEntity, String> {
    let index = int(input)?.cast_unsigned();
    // Minestom's chunk block index: x, then 23 bits of |y| and its sign, then z.
    let local = |v: u32| i32::try_from(v & 15).unwrap_or(0);
    let y = i32::try_from((index >> 4) & 0x007f_ffff).unwrap_or(0);
    let pos = BlockPos {
        x: chunk.x.wrapping_mul(16).wrapping_add(local(index)),
        y: if index & 0x0800_0000 == 0 { y } else { -y },
        z: chunk.z.wrapping_mul(16).wrapping_add(local(index >> 28)),
    };
    let id = match byte(input)? {
        0 => None,
        _ => Some(read_str(input, MAX_STRING).map_err(text)?),
    };
    let has_nbt = version <= 2 || byte(input)? != 0;
    let nbt = if !has_nbt {
        NbtCompound::new()
    } else if version <= 3 {
        NbtCompound::decode_named(input).map_err(text)?.1
    } else {
        NbtCompound::decode(input).map_err(text)?
    };
    Ok(RawEntity { pos, id, nbt })
}

/// Reads the heightmaps of a chunk into `chunk`.
pub(super) fn heightmaps(input: &mut &[u8], chunk: &mut Chunk) -> Result<(), String> {
    let mask = int(input)?.cast_unsigned();
    for bit in 0..32 {
        if mask & (1 << bit) == 0 {
            continue;
        }
        let len = length(input, 256, 8, "heightmap")?;
        let bytes = take(input, len * 8).map_err(text)?;
        let words: Vec<u64> = bytes
            .as_chunks::<8>()
            .0
            .iter()
            .map(|w| u64::from_be_bytes(*w))
            .collect();
        // The reference writes an empty array for an empty map, and has 32 slots.
        if let (false, Some(kind)) = (words.is_empty(), HEIGHTMAPS.get(bit)) {
            chunk
                .heightmaps
                .unpack(*kind, chunk.dimension.height, words)
                .map_err(text)?;
        }
    }
    Ok(())
}
