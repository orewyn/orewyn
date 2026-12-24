//! The writer of version 13.

use crate::protocol::{Nbt, NbtCompound};
use crate::storage::anvil::{ChunkCodec, ENTITIES_KEY, POI_KEY};
use orewyn_shared::world::{Chunk, LIGHT_BYTES};

use super::chunk::{CHUNK_EXTRA, CUSTOM, PARTS, check_user};
use super::{MAGIC, MAX_CHUNKS, MAX_PART, NEWEST, flag};
use crate::storage::whole::WorldImage;

/// Block states, biomes, sky light and block light.
type Section = (NbtCompound, NbtCompound, Option<Vec<i8>>, Option<Vec<i8>>);

/// The parts of one chunk, taken out of its Anvil NBT.
#[derive(Default)]
struct Parts {
    x: i32,
    z: i32,
    sections: Vec<Section>,
    heightmaps: Option<NbtCompound>,
    poi: Option<NbtCompound>,
    block_ticks: Option<NbtCompound>,
    fluid_ticks: Option<NbtCompound>,
    unknown: NbtCompound,
    block_entities: Option<NbtCompound>,
    entities: Option<NbtCompound>,
    custom: Option<NbtCompound>,
}

pub(super) fn write(codec: &ChunkCodec, image: &WorldImage) -> Result<Vec<u8>, String> {
    if image.chunks.len() > MAX_CHUNKS {
        return Err(format!(
            "{} chunks, but a Slime world holds {MAX_CHUNKS}",
            image.chunks.len()
        ));
    }
    check_user(&image.user)?;
    let parts = image
        .chunks
        .values()
        .map(|c| split(codec, c))
        .collect::<Result<Vec<_>, _>>()?;
    let flags = parts.iter().fold(0, |f, p| f | flags_of(p));
    let mut chunks = Vec::new();
    put_size(&mut chunks, parts.len())?;
    for part in &parts {
        put_chunk(&mut chunks, part, flags)?;
    }
    let mut out = MAGIC.to_be_bytes().to_vec();
    out.push(NEWEST);
    out.extend_from_slice(&codec.data_version.to_be_bytes());
    out.push(flags);
    put_zstd(&mut out, &chunks)?;
    put_zstd(&mut out, &image.user)?;
    Ok(out)
}

fn flags_of(parts: &Parts) -> u8 {
    let mut flags = 0;
    for (bit, has) in [
        (flag::POI, parts.poi.is_some()),
        (flag::BLOCK_TICKS, parts.block_ticks.is_some()),
        (flag::FLUID_TICKS, parts.fluid_ticks.is_some()),
    ] {
        flags |= if has { bit } else { 0 };
    }
    parts
        .unknown
        .iter()
        .filter_map(|(k, _)| k.parse::<u8>().ok())
        .fold(flags, |f, bit| f | bit)
}

fn compound(value: Option<Nbt>) -> Option<NbtCompound> {
    match value {
        Some(Nbt::Compound(c)) => Some(c),
        _ => None,
    }
}

/// `{name: list}`, or `None` for an empty or missing list.
fn wrapped(name: &str, value: Option<Nbt>) -> Option<NbtCompound> {
    match value {
        Some(Nbt::List(l)) if !l.items().is_empty() => {
            Some(NbtCompound::new().with(name, Nbt::List(l)))
        }
        _ => None,
    }
}

fn split(codec: &ChunkCodec, chunk: &Chunk) -> Result<Parts, String> {
    let mut nbt = codec.encode(chunk).map_err(|e| e.to_string())?;
    let mut out = Parts {
        x: chunk.pos.x,
        z: chunk.pos.z,
        sections: sections(codec, nbt.remove("sections"))?,
        heightmaps: compound(nbt.remove("Heightmaps")).filter(|c| c.iter().next().is_some()),
        poi: compound(nbt.remove(POI_KEY)),
        block_ticks: wrapped("block_ticks", nbt.remove("block_ticks")),
        fluid_ticks: wrapped("fluid_ticks", nbt.remove("fluid_ticks")),
        unknown: compound(nbt.remove(PARTS)).unwrap_or_default(),
        block_entities: wrapped("tileEntities", nbt.remove("block_entities")),
        entities: wrapped("entities", nbt.remove(ENTITIES_KEY)),
        custom: compound(nbt.remove(CUSTOM)),
    };
    for key in ["DataVersion", "xPos", "yPos", "zPos", "isLightOn"] {
        nbt.remove(key);
    }
    let mut extra = NbtCompound::new();
    for (key, value) in nbt.into_entries() {
        if !is_default(&key, &value) {
            extra.insert(key, value);
        }
    }
    if extra.iter().next().is_some() {
        out.custom
            .get_or_insert_default()
            .insert(CHUNK_EXTRA, Nbt::Compound(extra));
    }
    Ok(out)
}

/// Whether a key of a fresh chunk says nothing, so that it need not be kept.
fn is_default(key: &str, value: &Nbt) -> bool {
    match key {
        "status" => value.as_str() == Some("minecraft:full"),
        "LastUpdate" | "InhabitedTime" => *value == Nbt::Long(0),
        "structures" => value.as_compound().is_some_and(|c| {
            c.iter()
                .all(|(_, v)| v.as_compound().is_some_and(|c| c.iter().next().is_none()))
        }),
        _ => false,
    }
}

/// The sections inside the build height; light-only layers have no place in the file.
fn sections(codec: &ChunkCodec, value: Option<Nbt>) -> Result<Vec<Section>, String> {
    let Some(Nbt::List(entries)) = value else {
        return Err("a chunk without sections".into());
    };
    let mut out = Vec::with_capacity(codec.dimension.sections());
    for item in entries.into_items() {
        let Nbt::Compound(mut c) = item else { continue };
        let blocks = compound(c.remove("block_states"));
        let biomes = compound(c.remove("biomes"));
        let (Some(blocks), Some(biomes)) = (blocks, biomes) else {
            continue;
        };
        let mut light = |key| match c.remove(key) {
            Some(Nbt::ByteArray(a)) if a.len() == LIGHT_BYTES => Some(a),
            _ => None,
        };
        let (sky, block) = (light("SkyLight"), light("BlockLight"));
        out.push((blocks, biomes, sky, block));
    }
    Ok(out)
}

fn put_chunk(out: &mut Vec<u8>, parts: &Parts, flags: u8) -> Result<(), String> {
    out.extend_from_slice(&parts.x.to_be_bytes());
    out.extend_from_slice(&parts.z.to_be_bytes());
    put_size(out, parts.sections.len())?;
    for (blocks, biomes, sky, block) in &parts.sections {
        out.push(u8::from(block.is_some()) | (u8::from(sky.is_some()) << 1));
        for light in [sky, block].into_iter().flatten() {
            out.extend(light.iter().map(|b| b.cast_unsigned()));
        }
        put_compound(out, Some(blocks))?;
        put_compound(out, Some(biomes))?;
    }
    put_compound(out, parts.heightmaps.as_ref())?;
    for (bit, part) in [
        (flag::POI, &parts.poi),
        (flag::BLOCK_TICKS, &parts.block_ticks),
        (flag::FLUID_TICKS, &parts.fluid_ticks),
    ] {
        if flags & bit != 0 {
            put_compound(out, part.as_ref())?;
        }
    }
    for bit in (0..8)
        .map(|i| 1u8 << i)
        .filter(|b| flags & b & !flag::KNOWN != 0)
    {
        let bytes = match parts.unknown.get(&bit.to_string()) {
            Some(Nbt::ByteArray(a)) => a.as_slice(),
            _ => &[],
        };
        put_size(out, bytes.len())?;
        out.extend(bytes.iter().map(|b| b.cast_unsigned()));
    }
    put_compound(out, parts.block_entities.as_ref())?;
    put_compound(out, parts.entities.as_ref())?;
    put_compound(out, parts.custom.as_ref())
}

fn put_size(out: &mut Vec<u8>, n: usize) -> Result<(), String> {
    let n = i32::try_from(n).map_err(|_| format!("{n} is too large for a Slime file"))?;
    out.extend_from_slice(&n.to_be_bytes());
    Ok(())
}

/// The size and the named-root NBT of a compound, or a size of 0.
fn put_compound(out: &mut Vec<u8>, c: Option<&NbtCompound>) -> Result<(), String> {
    let at = out.len();
    out.extend_from_slice(&[0; 4]);
    if let Some(c) = c {
        c.encode_named("", out);
    }
    let size = i32::try_from(out.len() - at - 4).map_err(|_| "a part is too large".to_owned())?;
    if let Some(slot) = out.get_mut(at..at + 4) {
        slot.copy_from_slice(&size.to_be_bytes());
    }
    Ok(())
}

fn put_zstd(out: &mut Vec<u8>, data: &[u8]) -> Result<(), String> {
    if data.len() > MAX_PART {
        return Err(format!(
            "{} bytes, but a Slime part holds {MAX_PART}",
            data.len()
        ));
    }
    let packed = crate::storage::zstd::compress(data).map_err(|e| e.to_string())?;
    put_size(out, packed.len())?;
    put_size(out, data.len())?;
    out.extend_from_slice(&packed);
    Ok(())
}
