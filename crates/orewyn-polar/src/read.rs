//! The reader. Every length is checked against a limit and the bytes left before memory is
//! reserved for it.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::wire::{Nbt, NbtCompound, encode_to_vec, read_varint, take};
use orewyn_shared::world::{
    BlockEntity, Chunk, ChunkPos, ChunkSection, Dimension, Formats, Status, Strategy,
};

use super::raw::{self, RawChunk, blob, byte, length, text};
use super::{
    MAGIC, MAX_CHUNKS, MAX_CONTENT, Polar, USER_DATA, VERSION, light, palette, states, upgrade,
};
use crate::storage::whole::WorldImage;
use crate::storage::zstd;

/// The oldest `DataVersion` that is read: 1.18.
const OLDEST_DATA: i32 = 2860;

struct Reader<'a> {
    polar: &'a Polar,
    dimension: Dimension,
    version: i16,
    data_version: i32,
    formats: Formats,
    air: u32,
    plains: u32,
}

impl Reader<'_> {
    fn chunk(&self, input: &mut &[u8]) -> Result<Chunk, String> {
        let pos = ChunkPos {
            x: read_varint(input).map_err(text)?,
            z: read_varint(input).map_err(text)?,
        };
        let what = |e: String| format!("chunk ({}, {}): {e}", pos.x, pos.z);
        let count = self.dimension.sections();
        let sections = (0..count)
            .map(|_| raw::section(input, self.version))
            .collect::<Result<Vec<_>, _>>()
            .map_err(what)?;
        let entities = length(input, count * 4096, 6, "block entities")?;
        let entities = (0..entities)
            .map(|_| raw::entity(input, self.version, pos))
            .collect::<Result<Vec<_>, _>>()
            .map_err(what)?;
        let mut raw = RawChunk { sections, entities };
        let mut chunk = Chunk::empty(pos, self.dimension, self.formats, self.air, self.plains);
        raw::heightmaps(input, &mut chunk).map_err(what)?;
        if self.version > 2 {
            let user = blob(input, "chunk user data")?;
            if !user.is_empty() {
                let bytes = user.into_iter().map(u8::cast_signed).collect();
                let opaque = NbtCompound::new().with(USER_DATA, Nbt::ByteArray(bytes));
                chunk.opaque = encode_to_vec(&opaque).into();
            }
        }
        if self.data_version < self.polar.data_version {
            upgrade::chunk(self.polar, self.data_version, &mut raw).map_err(what)?;
        }
        self.fill(raw, &mut chunk).map_err(what)?;
        Ok(chunk)
    }

    /// Turns names into IDs and moves the sections into `chunk`.
    fn fill(&self, raw: RawChunk, chunk: &mut Chunk) -> Result<(), String> {
        let light = chunk.light.make_mut();
        for (i, section) in raw.sections.into_iter().enumerate() {
            let Some(section) = section else { continue };
            let blocks = section.blocks.names.iter();
            let blocks = blocks
                .map(|n| states::block_id(&self.polar.blocks, n))
                .collect::<Result<Vec<_>, _>>()?;
            let biomes = section.biomes.names.iter();
            let biomes = biomes
                .map(|n| states::biome_id(&self.polar.biomes, n))
                .collect::<Result<Vec<_>, _>>()?;
            if let Some(target) = chunk.sections.get_mut(i) {
                *target = ChunkSection {
                    blocks: palette::build(self.formats.blocks, blocks, section.blocks.words)?,
                    biomes: palette::build(self.formats.biomes, biomes, section.biomes.words)?,
                };
            }
            if let Some(slot) = light.block.get_mut(i + 1) {
                *slot = section.light.0;
            }
            if let Some(slot) = light.sky.get_mut(i + 1) {
                *slot = section.light.1;
            }
        }
        light::finish(light, self.dimension);
        for mut entity in raw.entities {
            if let Some(id) = entity.id {
                entity.nbt.insert("id", Nbt::String(id));
            }
            let nbt = encode_to_vec(&entity.nbt);
            let pos = entity.pos;
            chunk
                .block_entities
                .make_mut()
                .insert(pos, BlockEntity { pos, nbt });
        }
        // Polar has no status: what it holds is a finished chunk.
        chunk.status = Status::Full;
        Ok(())
    }
}

/// The header: the version, the data version and the world bytes, decompressed.
fn header<'a>(polar: &Polar, mut input: &'a [u8]) -> Result<(i16, i32, Cow<'a, [u8]>), String> {
    if take(&mut input, 4).map_err(|_| "not a Polar file")? != MAGIC {
        return Err("not a Polar file".into());
    }
    let version = take(&mut input, 2).map_err(text)?;
    let version = i16::from_be_bytes(version.try_into().map_err(text)?);
    if !(1..=VERSION).contains(&version) {
        return Err(format!(
            "Polar version {version}; this reads versions 1 to {VERSION}"
        ));
    }
    let data_version = if version >= 6 {
        read_varint(&mut input).map_err(text)?
    } else {
        polar.data_version
    };
    if data_version > polar.data_version {
        return Err(format!(
            "DataVersion {data_version} is newer than {}",
            polar.data_version
        ));
    }
    if data_version < OLDEST_DATA {
        return Err(format!(
            "DataVersion {data_version}: data from before 1.18 ({OLDEST_DATA}) is not read"
        ));
    }
    let compression = byte(&mut input)?;
    let length = read_varint(&mut input).map_err(text)?;
    let length = usize::try_from(length)
        .ok()
        .filter(|n| *n <= MAX_CONTENT)
        .ok_or_else(|| format!("{length} bytes of world data; the most is {MAX_CONTENT}"))?;
    let content = match compression {
        0 => Cow::Borrowed(input),
        1 => Cow::Owned(zstd::decompress(input, length).map_err(text)?),
        other => return Err(format!("compression {other}")),
    };
    if content.len() != length {
        return Err(format!("{} bytes where {length} belong", content.len()));
    }
    Ok((version, data_version, content))
}

pub(super) fn decode(
    polar: &Polar,
    bytes: &[u8],
    dimension: Dimension,
) -> Result<WorldImage, String> {
    let (version, data_version, content) = header(polar, bytes)?;
    let input = &mut content.as_ref();
    let (min, max) = (byte(input)?.cast_signed(), byte(input)?.cast_signed());
    let lowest = dimension.min_y >> 4;
    let highest = lowest + i32::try_from(dimension.sections()).map_err(text)? - 1;
    if (i32::from(min), i32::from(max)) != (lowest, highest) {
        return Err(format!(
            "the file has chunk sections {min} to {max}, the dimension {lowest} to {highest}"
        ));
    }
    let user = if version > 4 {
        blob(input, "world user data")?
    } else {
        Vec::new()
    };
    let reader = Reader {
        polar,
        dimension,
        version,
        data_version,
        formats: Formats {
            blocks: Strategy::Blocks {
                global_bits: polar.blocks.global_bits(),
            },
            biomes: Strategy::Biomes {
                global_bits: polar.biomes.global_bits(),
            },
        },
        air: states::block_id(&polar.blocks, "minecraft:air")?,
        plains: states::biome_id(&polar.biomes, "minecraft:plains")?,
    };
    let count = length(input, MAX_CHUNKS, 2 + dimension.sections(), "chunks")?;
    let mut chunks = BTreeMap::new();
    for _ in 0..count {
        let chunk = reader.chunk(input)?;
        let pos = chunk.pos;
        if chunks.insert(pos, Arc::new(chunk)).is_some() {
            return Err(format!("chunk ({}, {}) is there twice", pos.x, pos.z));
        }
    }
    if !input.is_empty() {
        return Err(format!("{} bytes after the last chunk", input.len()));
    }
    Ok(WorldImage {
        chunks,
        user,
        ..WorldImage::default()
    })
}
