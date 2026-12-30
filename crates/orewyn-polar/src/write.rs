//! The writer: always version 8, compressed with zstd.

use crate::wire::{Decode as _, Encode as _, Nbt, NbtCompound, write_len, write_str, write_varint};
use orewyn_shared::world::{BlockEntity, Chunk, ChunkSection, Dimension, Status};

use super::{HEIGHTMAPS, MAGIC, Polar, USER_DATA, VERSION, light, palette, states};
use crate::storage::whole::WorldImage;
use crate::storage::zstd;

fn words(out: &mut Vec<u8>, words: &[u64]) {
    write_len(out, words.len());
    out.extend(words.iter().flat_map(|w| w.to_be_bytes()));
}

fn container(
    out: &mut Vec<u8>,
    ids: &[u32],
    packed: &[u64],
    name: impl Fn(u32) -> Result<String, String>,
) -> Result<(), String> {
    write_len(out, ids.len());
    for id in ids {
        write_str(out, &name(*id)?);
    }
    if ids.len() > 1 {
        words(out, packed);
    }
    Ok(())
}

fn section(
    polar: &Polar,
    out: &mut Vec<u8>,
    section: &ChunkSection,
    chunk: &Chunk,
    index: usize,
) -> Result<(), String> {
    let (blocks, block_words) = palette::split(&section.blocks)?;
    let (biomes, biome_words) = palette::split(&section.biomes)?;
    let block = chunk.light.block.get(index + 1);
    let sky = chunk.light.sky.get(index + 1);
    out.push(0); // Not empty. An empty section would lose the light and another biome.
    container(out, &blocks, &block_words, |id| {
        states::block_text(&polar.blocks, id)
    })?;
    container(out, &biomes, &biome_words, |id| {
        states::biome_text(&polar.biomes, id)
    })?;
    light::write(out, block);
    light::write(out, sky);
    Ok(())
}

fn entity(out: &mut Vec<u8>, entity: &BlockEntity) -> Result<(), String> {
    let pos = entity.pos;
    let index = (pos.x & 15).cast_unsigned()
        | (pos.y.unsigned_abs() & 0x007f_ffff) << 4
        | u32::from(pos.y < 0) << 27
        | (pos.z & 15).cast_unsigned() << 28;
    out.extend(index.to_be_bytes());
    let all = NbtCompound::decode(&mut entity.nbt.as_slice())
        .map_err(|e| format!("a block entity's NBT: {e}"))?;
    let mut rest = NbtCompound::new();
    let mut id = None;
    for (k, v) in all.iter() {
        match v.as_str() {
            Some(name) if k == "id" => id = Some(name),
            _ => rest.insert(k, v.clone()),
        }
    }
    out.push(u8::from(id.is_some()));
    if let Some(id) = id {
        write_str(out, id);
    }
    let has_nbt = !rest.is_empty();
    out.push(u8::from(has_nbt));
    if has_nbt {
        rest.encode(out);
    }
    Ok(())
}

fn opaque(chunk: &Chunk) -> Result<NbtCompound, String> {
    if chunk.opaque.is_empty() {
        return Ok(NbtCompound::new());
    }
    NbtCompound::decode(&mut chunk.opaque.as_slice()).map_err(|e| format!("the opaque part: {e}"))
}

fn chunk(polar: &Polar, out: &mut Vec<u8>, chunk: &Chunk) -> Result<(), String> {
    write_varint(out, chunk.pos.x);
    write_varint(out, chunk.pos.z);
    for (i, s) in chunk.sections.iter().enumerate() {
        section(polar, out, s, chunk, i)?;
    }
    write_len(out, chunk.block_entities.len());
    for e in chunk.block_entities.values() {
        entity(out, e)?;
    }
    let maps: Vec<(usize, Vec<u64>)> = HEIGHTMAPS
        .iter()
        .enumerate()
        .filter_map(|(bit, kind)| {
            Some((bit, chunk.heightmaps.pack(*kind, chunk.dimension.height)?))
        })
        .collect();
    let mask = maps.iter().fold(0u32, |m, (bit, _)| m | 1 << bit);
    out.extend(mask.to_be_bytes());
    for (_, packed) in &maps {
        words(out, packed);
    }
    match opaque(chunk)?.get(USER_DATA) {
        Some(Nbt::ByteArray(user)) => {
            write_len(out, user.len());
            out.extend(user.iter().map(|b| b.cast_unsigned()));
        }
        _ => write_len(out, 0),
    }
    Ok(())
}

pub(super) fn encode(
    polar: &Polar,
    image: &WorldImage,
    dimension: Dimension,
) -> Result<Vec<u8>, String> {
    let lowest = dimension.min_y >> 4;
    let highest = lowest + i32::try_from(dimension.sections()).unwrap_or(0) - 1;
    let byte = |y: i32| {
        i8::try_from(y)
            .map(i8::cast_unsigned)
            .map_err(|_| format!("Polar cannot hold chunk section {y}"))
    };
    // Polar has no status, so a partly generated chunk would be read as finished: leave it out,
    // and it is generated again.
    let full: Vec<&Chunk> = image
        .chunks
        .values()
        .filter(|c| c.status == Status::Full)
        .map(|c| &**c)
        .collect();
    let mut content = vec![byte(lowest)?, byte(highest)?];
    write_len(&mut content, image.user.len());
    content.extend_from_slice(&image.user);
    write_len(&mut content, full.len());
    for c in full {
        if c.sections.len() != dimension.sections() {
            return Err("a chunk does not have the height of the dimension".into());
        }
        chunk(polar, &mut content, c)?;
    }
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_be_bytes());
    write_varint(&mut out, polar.data_version);
    out.push(1);
    write_len(&mut out, content.len());
    out.extend(zstd::compress(&content).map_err(|e| e.to_string())?);
    Ok(out)
}

/// Whether an NBT value holds nothing: empty lists and compounds of empty things.
fn empty(value: &Nbt) -> bool {
    match value {
        Nbt::List(l) => l.items().iter().all(empty),
        Nbt::Compound(c) => c.iter().all(|(_, v)| empty(v)),
        _ => false,
    }
}

#[allow(
    clippy::unneeded_field_pattern,
    reason = "a new field of a chunk must not compile until its loss is decided"
)]
pub(super) fn losses(chunk: &Chunk) -> Vec<&'static str> {
    // Every field is named, so that a new one does not compile until it is decided here.
    let Chunk {
        // Written, or what the file's reader already knows.
        pos: _,
        dimension: _,
        sections: _,
        heightmaps: _,
        block_entities: _,
        formats: _,
        // A ticket is held by a mob. The mobs are lost, so their points are free again.
        claims: _,
        status,
        light,
        ticks,
        falling,
        minecarts,
        boats,
        placed,
        entities,
        data,
        // Read below, through `opaque`.
        opaque: _,
    } = chunk;
    if *status != Status::Full {
        return vec!["partly generated chunks"];
    }
    let mut lost = Vec::new();
    if light::lost(light) {
        lost.push("light below and above the build height");
    }
    if !ticks.is_empty() {
        lost.push("scheduled ticks");
    }
    let held = [
        falling.as_ref().map(Vec::len),
        minecarts.as_ref().map(Vec::len),
        boats.as_ref().map(Vec::len),
        placed.as_ref().map(|list| list.len()),
        entities.as_ref().map(|list| list.len()),
    ];
    if held.into_iter().flatten().any(|count| count > 0) {
        lost.push("entities");
    }
    if !data.is_empty() {
        lost.push("plugin data");
    }
    let Ok(extra) = opaque(chunk) else {
        return lost;
    };
    for (key, value) in extra.iter() {
        let what = match key {
            // Bookkeeping that vanilla rebuilds.
            USER_DATA | "LastUpdate" | "InhabitedTime" => continue,
            _ if empty(value) => continue,
            "entities" => "entities",
            "structures" => "structure data",
            _ => "other chunk data",
        };
        if !lost.contains(&what) {
            lost.push(what);
        }
    }
    lost
}
