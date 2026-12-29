//! The chunk step that every version shares: the parts of a Slime chunk become the NBT of an
//! Anvil chunk, which `ChunkCodec` reads. What the model does not hold ends in `Chunk::opaque`.

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_anvil::{ChunkCodec, ENTITIES_KEY, POI_KEY};
use orewyn_model::model::world_upgrade::UPGRADE_CHUNK;
use orewyn_model::wire::{Encode as _, Nbt, NbtCompound, NbtList};
use orewyn_shared::world::Chunk;

use super::cursor::{Cursor, parse};
use super::sections::{add_sections, read_sections};
use super::{MAX_CHUNKS, MAX_PART, Slime, flag};
use orewyn_storage::WorldImage;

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
    /// Whether the block entities and the entities of a chunk are compressed, with no
    /// custom compound after them (version 11).
    pub packed: bool,
    /// Whether chunks may stand again after the counted ones. The tool appended them until
    /// January 2024, and read only the counted ones.
    pub repeats: bool,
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
    // What the compressed parts of all chunks may expand to, together.
    let mut budget = MAX_PART;
    for _ in 0..count {
        let nbt = read_chunk(codec, &mut chunks, layout, &mut budget)?;
        insert(&mut image, decode(slime, codec, nbt, data_version)?)?;
    }
    if !layout.repeats {
        chunks.finish()?;
    }
    image.user = input.zstd("the world's extra data")?;
    Ok(image)
}

/// Adds a chunk that the file must hold once.
pub(super) fn insert(image: &mut WorldImage, chunk: Chunk) -> Result<(), String> {
    let pos = chunk.pos;
    match image.chunks.insert(pos, Arc::new(chunk)) {
        None => Ok(()),
        Some(_) => Err(format!("chunk ({}, {}) is there twice", pos.x, pos.z)),
    }
}

/// The section count of the chunk at `x` and `z`, which must be that of the dimension.
pub(super) fn section_count(
    codec: &ChunkCodec,
    input: &mut Cursor<'_>,
    (x, z): (i32, i32),
) -> Result<usize, String> {
    let count = codec.dimension.sections();
    let found = input.size(usize::MAX, "a section count")?;
    if found == count {
        Ok(count)
    } else {
        Err(format!(
            "chunk ({x}, {z}) has {found} sections, but the dimension has {count}"
        ))
    }
}

pub(super) fn decode(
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
    budget: &mut usize,
) -> Result<NbtCompound, String> {
    let (x, z) = (input.i32()?, input.i32()?);
    let count = section_count(codec, input, (x, z))?;
    let min = codec.dimension.min_y >> 4;
    let mut nbt = chunk_nbt(codec, x, z);
    let sections = read_sections(input, count, min, layout)?;
    add_sections(&mut nbt, sections, min)?;
    if let Some(maps) = input.compound("the heightmaps")? {
        nbt.insert("Heightmaps", Nbt::Compound(maps));
    }
    read_parts(input, layout.flags, &mut nbt)?;
    for (part, key, name) in [
        ("the block entities", "tileEntities", "block_entities"),
        ("the entities", "entities", ENTITIES_KEY),
    ] {
        let found = if layout.packed {
            let data = input.zstd_within(*budget, part)?;
            *budget -= data.len();
            Some(parse(&data, part)?)
        } else {
            input.compound(part)?
        };
        let old_key = if key == "tileEntities" { "tiles" } else { key };
        if let Some(items) = found.and_then(|mut c| c.remove(key).or_else(|| c.remove(old_key))) {
            nbt.insert(name, items);
        }
    }
    if !layout.packed
        && let Some(custom) = input.compound("a chunk's custom data")?
    {
        read_custom(custom, &mut nbt);
    }
    Ok(nbt)
}

/// The Anvil NBT of a finished chunk, before its parts.
pub(super) fn chunk_nbt(codec: &ChunkCodec, x: i32, z: i32) -> NbtCompound {
    NbtCompound::new()
        .with("DataVersion", Nbt::Int(codec.data_version))
        .with("xPos", Nbt::Int(x))
        .with("yPos", Nbt::Int(codec.dimension.min_y >> 4))
        .with("zPos", Nbt::Int(z))
        .with("status", Nbt::String("minecraft:full".into()))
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

/// Splits the custom compound of a file into the chunk NBT that Orewyn put there and the rest.
fn read_custom(mut custom: NbtCompound, nbt: &mut NbtCompound) {
    if let Some(Nbt::Compound(extra)) = custom.remove(CHUNK_EXTRA) {
        // A file must not replace what its own parts said; the status has no part.
        let parts: BTreeSet<String> = nbt.iter().map(|(key, _)| key.to_owned()).collect();
        let new = extra.into_entries();
        nbt.extend(new.filter(|(key, _)| key == "status" || !parts.contains(key)));
    }
    if !custom.is_empty() {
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
