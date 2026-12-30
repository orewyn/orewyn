//! The answers of `orewyn:world-gen/structures` and `host:old-chunks`.

use super::reader::{Reader, put_blob, put_count};
use super::{decode_chunk, encode_chunk};
use crate::nbt;
use crate::world::behaviour::Built;
use crate::world::error::WorldError;
use crate::world::prelude::*;
use crate::world::provider::{Found, OldChunk};
use crate::world::tag::Compound;

fn put_pos(out: &mut Vec<u8>, pos: [i32; 3]) {
    out.extend(pos.iter().flat_map(|v| v.to_le_bytes()));
}

fn pos(r: &mut Reader<'_>) -> Result<[i32; 3], WorldError> {
    Ok([r.i32()?, r.i32()?, r.i32()?])
}

/// What a search found as bytes. There are no bytes when it found nothing.
#[must_use]
pub fn encode_found(found: Option<&Found>) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(found) = found {
        put_pos(&mut out, found.at.into());
        put_blob(&mut out, found.id.as_bytes());
    }
    out
}

/// Reads [`encode_found`] bytes.
///
/// # Errors
///
/// Fails on bytes that end early, run on or hold an ID that is not UTF-8.
pub fn decode_found(bytes: &[u8]) -> Result<Option<Found>, WorldError> {
    if bytes.is_empty() {
        return Ok(None);
    }
    let mut r = Reader::new(bytes);
    let at = pos(&mut r)?.into();
    let id = core::str::from_utf8(r.blob()?)
        .map_err(|_| WorldError::Malformed("an ID is not UTF-8"))?
        .into();
    r.finish()?;
    Ok(Some(Found { id, at }))
}

/// The answer of a search for the nearest biome or point of interest, from the host to a
/// plugin. It is the byte 0 and [`encode_found`], or the byte 1 and why the search failed.
#[must_use]
pub fn encode_nearest(answer: &Result<Option<Found>, String>) -> Vec<u8> {
    match answer {
        Ok(found) => [&[0][..], &encode_found(found.as_ref())].concat(),
        Err(why) => [&[1][..], why.as_bytes()].concat(),
    }
}

/// Reads [`encode_nearest`] bytes. `None` is when they are not such bytes.
#[must_use]
pub fn decode_nearest(bytes: &[u8]) -> Option<Result<Option<Found>, String>> {
    match bytes.split_first()? {
        (0, found) => decode_found(found).ok().map(Ok),
        (1, why) => core::str::from_utf8(why).ok().map(|why| Err(why.into())),
        _ => None,
    }
}

fn put_compounds(out: &mut Vec<u8>, list: &[([i32; 3], Compound)]) {
    put_count(out, list.len());
    for (at, data) in list {
        put_pos(out, *at);
        put_blob(out, &nbt::write_unnamed(data));
    }
}

fn compounds(r: &mut Reader<'_>) -> Result<Vec<([i32; 3], Compound)>, WorldError> {
    let mut list = Vec::new();
    for _ in 0..r.count(16)? {
        let at = pos(r)?;
        let data = nbt::read_unnamed(r.blob()?)
            .map_err(|_| WorldError::Malformed("data is not an NBT compound"))?;
        list.push((at, data));
    }
    Ok(list)
}

/// The blocks of a placed structure as bytes. `None`, the structure does not start there,
/// is no bytes.
#[must_use]
pub fn encode_built(built: Option<&Built>) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(built) = built {
        put_count(&mut out, built.blocks.len());
        for (at, state) in &built.blocks {
            put_pos(&mut out, *at);
            out.extend(state.to_le_bytes());
        }
        put_compounds(&mut out, &built.block_entities);
        put_compounds(&mut out, &built.entities);
    }
    out
}

/// Reads [`encode_built`] bytes.
///
/// # Errors
///
/// Fails on bytes that end early, run on or hold data that is no NBT compound.
pub fn decode_built(bytes: &[u8]) -> Result<Option<Built>, WorldError> {
    if bytes.is_empty() {
        return Ok(None);
    }
    let mut r = Reader::new(bytes);
    let mut built = Built::default();
    for _ in 0..r.count(16)? {
        built.blocks.push((pos(&mut r)?, r.u32()?));
    }
    built.block_entities = compounds(&mut r)?;
    built.entities = compounds(&mut r)?;
    r.finish()?;
    Ok(Some(built))
}

/// An old chunk as bytes. There are no bytes when there is none.
#[must_use]
pub fn encode_old_chunk(old: Option<&OldChunk>) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(old) = old {
        out.extend(old.min_section.to_le_bytes());
        out.extend(old.max_section.to_le_bytes());
        let heights = old.heights.as_deref().unwrap_or_default();
        put_count(&mut out, heights.len());
        out.extend(heights.iter().flat_map(|h| h.to_le_bytes()));
        put_blob(&mut out, &encode_chunk(&old.chunk));
    }
    out
}

/// Reads [`encode_old_chunk`] bytes.
///
/// # Errors
///
/// As [`decode_chunk`].
pub fn decode_old_chunk(bytes: &[u8]) -> Result<Option<OldChunk>, WorldError> {
    if bytes.is_empty() {
        return Ok(None);
    }
    let mut r = Reader::new(bytes);
    let (min_section, max_section) = (r.i32()?, r.i32()?);
    let mut heights = Vec::new();
    for _ in 0..r.count(4)? {
        heights.push(f32::from_bits(r.u32()?));
    }
    let chunk = decode_chunk(r.blob()?)?;
    r.finish()?;
    Ok(Some(OldChunk {
        chunk,
        min_section,
        max_section,
        heights: (!heights.is_empty()).then_some(heights),
    }))
}
