//! The chunk step that every version shares: the parts of a Slime chunk become the NBT of an
//! Anvil chunk, which `ChunkCodec` reads. What the model does not hold ends in `Chunk::opaque`.

use std::collections::BTreeSet;

use crate::model::world_upgrade::UPGRADE_CHUNK;
use crate::storage::anvil::{ChunkCodec, ENTITIES_KEY, POI_KEY};
use crate::wire::{Encode as _, Nbt, NbtCompound, NbtList};
use orewyn_shared::world::{Chunk, LIGHT_BYTES};

use super::cursor::{Cursor, parse};
use super::{MAX_CHUNKS, Slime, flag};
use crate::storage::whole::WorldImage;

/// The opaque key of the custom compound of a chunk.
pub(super) const CUSTOM: &str = "orewyn:slime_custom";
/// The opaque key of the parts behind unknown flags, by flag value.
pub(super) const PARTS: &str = "orewyn:slime_parts";
/// The key in the custom compound of a file that carries the chunk NBT that Slime has no place
/// for, such as structures and the status of an unfinished chunk.
pub(super) const CHUNK_EXTRA: &str = "orewyn:chunk";

/// The `DataVersion` that renamed the status of a chunk from `Status`.
const LOWER_CASE_STATUS: i32 = 5116;

/// The bytes of a chunk with no sections and every part empty.
const MIN_CHUNK: usize = 28;

/// The sky light and the block light of one section, each if the file has it.
pub(super) type Light<'a> = [Option<&'a [u8]>; 2];

/// How the versions differ after the header.
pub(super) struct Layout {
    /// The world flags, which say what each chunk has.
    pub flags: u8,
    /// Reads the light in front of a section.
    pub light: for<'a> fn(&mut Cursor<'a>) -> Result<Light<'a>, String>,
}

/// Everything after the header of a file.
pub(super) fn read_body(
    slime: &Slime,
    codec: &ChunkCodec,
    input: &mut Cursor<'_>,
    data_version: i32,
    layout: &Layout,
) -> Result<WorldImage, String> {
    let data = input.zstd("the chunks")?;
    let mut chunks = Cursor::new(&data);
    let count = chunks.size(MAX_CHUNKS.min(data.len() / MIN_CHUNK), "the chunk count")?;
    let mut image = WorldImage::default();
    for _ in 0..count {
        let nbt = read_chunk(codec, &mut chunks, layout)?;
        let chunk = decode(slime, codec, nbt, data_version)?;
        let pos = chunk.pos;
        if image.chunks.insert(pos, chunk).is_some() {
            return Err(format!("chunk ({}, {}) is there twice", pos.x, pos.z));
        }
    }
    chunks.finish()?;
    image.user = input.zstd("the world's extra data")?;
    Ok(image)
}

fn decode(
    slime: &Slime,
    codec: &ChunkCodec,
    mut nbt: NbtCompound,
    data_version: i32,
) -> Result<Chunk, String> {
    if data_version != codec.data_version {
        // The upgrade reads the keys that the version had.
        if data_version < LOWER_CASE_STATUS
            && let Some(status) = nbt.remove("status")
        {
            nbt.insert("Status", status);
        }
        // ponytail: the whole chunk goes to the upgrader as a chunk, entities and POI included.
        // The provider upgrades the entities with it; POI stay as they are.
        let mut old = Vec::new();
        Nbt::Compound(nbt).encode(&mut old);
        let new = slime.upgrader.upgrade(UPGRADE_CHUNK, data_version, &old)?;
        nbt = NbtCompound::decode_stored(&mut new.as_slice()).map_err(|e| e.to_string())?;
        nbt.insert("DataVersion", Nbt::Int(codec.data_version));
    }
    codec.decode(&nbt).map_err(|e| e.to_string())
}

/// One chunk as Anvil chunk NBT.
fn read_chunk(
    codec: &ChunkCodec,
    input: &mut Cursor<'_>,
    layout: &Layout,
) -> Result<NbtCompound, String> {
    let (x, z) = (input.i32()?, input.i32()?);
    let count = codec.dimension.sections();
    let found = input.size(usize::MAX, "a section count")?;
    if found != count {
        return Err(format!(
            "chunk ({x}, {z}) has {found} sections, but the dimension has {count}"
        ));
    }
    let min = codec.dimension.min_y >> 4;
    let mut nbt = NbtCompound::new()
        .with("DataVersion", Nbt::Int(codec.data_version))
        .with("xPos", Nbt::Int(x))
        .with("yPos", Nbt::Int(min))
        .with("zPos", Nbt::Int(z))
        .with("status", Nbt::String("minecraft:full".into()));
    let (sections, lit, sky) = read_sections(input, count, min, layout)?;
    nbt.insert("sections", list(sections)?);
    if lit {
        nbt.insert("isLightOn", Nbt::Byte(1));
        if sky {
            add_sky_above(&mut nbt, min, count)?;
        }
    }
    if let Some(maps) = input.compound("the heightmaps")? {
        nbt.insert("Heightmaps", Nbt::Compound(maps));
    }
    read_parts(input, layout.flags, &mut nbt)?;
    for (part, key, name) in [
        ("the block entities", "tileEntities", "block_entities"),
        ("the entities", "entities", ENTITIES_KEY),
    ] {
        if let Some(items) = input.compound(part)?.and_then(|mut c| c.remove(key)) {
            nbt.insert(name, items);
        }
    }
    if let Some(custom) = input.compound("a chunk's custom data")? {
        read_custom(custom, &mut nbt);
    }
    Ok(nbt)
}

/// The sections, whether any has light, and whether any has sky light.
fn read_sections(
    input: &mut Cursor<'_>,
    count: usize,
    min: i32,
    layout: &Layout,
) -> Result<(Vec<Nbt>, bool, bool), String> {
    let mut sections = Vec::with_capacity(count);
    let (mut lit, mut sky) = (false, false);
    for y in (min..).take(count) {
        let y = i8::try_from(y).map_err(|_| "the dimension is too high".to_owned())?;
        let [sky_light, block_light] = (layout.light)(input)?;
        let mut section = NbtCompound::new().with("Y", Nbt::Byte(y));
        for (bytes, key) in [(sky_light, "SkyLight"), (block_light, "BlockLight")] {
            if let Some(bytes) = bytes {
                let bytes = bytes.iter().map(|b| b.cast_signed()).collect();
                section.insert(key, Nbt::ByteArray(bytes));
            }
        }
        lit |= sky_light.is_some() || block_light.is_some();
        sky |= sky_light.is_some();
        for (part, key) in [("block states", "block_states"), ("biomes", "biomes")] {
            let c = input
                .compound(part)?
                .ok_or_else(|| format!("a section has no {part}"))?;
            section.insert(key, Nbt::Compound(c));
        }
        sections.push(Nbt::Compound(section));
    }
    Ok((sections, lit, sky))
}

/// The layer above the build height has no place in the file: it is open sky.
fn add_sky_above(nbt: &mut NbtCompound, min: i32, count: usize) -> Result<(), String> {
    let y = i32::try_from(count)
        .ok()
        .and_then(|n| i8::try_from(min + n).ok());
    let (Some(y), Some(Nbt::List(sections))) = (y, nbt.remove("sections")) else {
        return Err("the dimension is too high".into());
    };
    let mut items = sections.into_items();
    items.push(Nbt::Compound(
        NbtCompound::new()
            .with("Y", Nbt::Byte(y))
            .with("SkyLight", Nbt::ByteArray(vec![-1; LIGHT_BYTES])),
    ));
    nbt.insert("sections", list(items)?);
    Ok(())
}

/// The parts that the world flags add: POI, the two tick lists, then unknown ones by flag value.
fn read_parts(input: &mut Cursor<'_>, flags: u8, nbt: &mut NbtCompound) -> Result<(), String> {
    if flags & flag::POI != 0
        && let Some(poi) = input.compound("the POI")?
    {
        nbt.insert(POI_KEY, Nbt::Compound(poi));
    }
    // The description contradicts itself on the order of the two tick parts, so each is known by
    // the name of the list inside it, not by its place.
    for bit in [flag::BLOCK_TICKS, flag::FLUID_TICKS] {
        if flags & bit != 0
            && let Some(mut part) = input.compound("scheduled ticks")?
        {
            for key in ["block_ticks", "fluid_ticks"] {
                if let Some(ticks) = part.remove(key) {
                    nbt.insert(key, ticks);
                }
            }
        }
    }
    let mut unknown = NbtCompound::new();
    for bit in (0..8)
        .map(|i| 1u8 << i)
        .filter(|b| flags & b & !flag::KNOWN != 0)
    {
        let bytes = input.blob("an unknown part")?;
        let bytes = bytes.iter().map(|b| b.cast_signed()).collect();
        unknown.insert(bit.to_string(), Nbt::ByteArray(bytes));
    }
    if flags & !flag::KNOWN != 0 {
        nbt.insert(PARTS, Nbt::Compound(unknown));
    }
    Ok(())
}

/// Splits the custom compound of a file into the chunk NBT that orewyn put there and the rest.
fn read_custom(mut custom: NbtCompound, nbt: &mut NbtCompound) {
    if let Some(Nbt::Compound(extra)) = custom.remove(CHUNK_EXTRA) {
        // A file must not replace what its own parts said; the status has no part.
        let parts: BTreeSet<String> = nbt.iter().map(|(key, _)| key.to_owned()).collect();
        let new = extra.into_entries();
        nbt.extend(new.filter(|(key, _)| key == "status" || !parts.contains(key)));
    }
    if custom.iter().next().is_some() {
        nbt.insert(CUSTOM, Nbt::Compound(custom));
    }
}

pub(super) fn list(items: Vec<Nbt>) -> Result<Nbt, String> {
    NbtList::new(items)
        .map(Nbt::List)
        .map_err(|e| e.to_string())
}

/// The world's extra compound, checked before it is written back.
pub(super) fn check_user(user: &[u8]) -> Result<(), String> {
    if user.is_empty() {
        return Ok(());
    }
    parse(user, "the world's extra data").map(|_| ())
}

#[cfg(test)]
#[path = "chunk_tests.rs"]
mod tests;
