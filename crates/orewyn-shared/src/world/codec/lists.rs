//! Lists and small tables that the engine contracts carry as bytes.

use super::reader::{Reader, put_blob};
use crate::world::error::WorldError;
use crate::world::pos::ChunkPos;
use crate::world::prelude::*;

/// A neighbour chunk of a generation or light step: its offset from the chunk that is made, and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Neighbour {
    /// Chunk offset in x, from -127 to 127.
    pub dx: i8,
    /// Chunk offset in z.
    pub dz: i8,
    /// The chunk, as [`super::encode_chunk`] gives it.
    pub chunk: Vec<u8>,
}

/// The neighbours as bytes: a count, then for each the two offsets and the chunk bytes.
#[must_use]
pub fn encode_neighbours(list: &[Neighbour]) -> Vec<u8> {
    let mut out = u32::try_from(list.len())
        .unwrap_or(u32::MAX)
        .to_le_bytes()
        .to_vec();
    for n in list {
        out.extend(n.dx.to_le_bytes());
        out.extend(n.dz.to_le_bytes());
        put_blob(&mut out, &n.chunk);
    }
    out
}

/// Reads neighbours from [`encode_neighbours`] bytes.
///
/// # Errors
///
/// Fails on bytes that end early or have a wrong count.
pub fn decode_neighbours(bytes: &[u8]) -> Result<Vec<Neighbour>, WorldError> {
    let mut r = Reader::new(bytes);
    let mut out = Vec::new();
    for _ in 0..r.count(6)? {
        let dx = i8::from_le_bytes([r.u8()?]);
        let dz = i8::from_le_bytes([r.u8()?]);
        out.push(Neighbour {
            dx,
            dz,
            chunk: r.blob()?.to_vec(),
        });
    }
    r.finish()?;
    Ok(out)
}

/// The chunks to make of a tile as bytes: a count, then x and z of each.
#[must_use]
pub fn encode_positions(list: &[ChunkPos]) -> Vec<u8> {
    let count = u32::try_from(list.len()).unwrap_or(u32::MAX);
    let places = list.iter().flat_map(|p| [p.x, p.z]);
    let bytes = places.flat_map(i32::to_le_bytes);
    count.to_le_bytes().into_iter().chain(bytes).collect()
}

/// Reads positions from [`encode_positions`] bytes.
///
/// # Errors
///
/// Fails on bytes that end early or have a wrong count.
pub fn decode_positions(bytes: &[u8]) -> Result<Vec<ChunkPos>, WorldError> {
    let mut r = Reader::new(bytes);
    let mut out = Vec::new();
    for _ in 0..r.count(8)? {
        out.push(ChunkPos {
            x: r.i32()?,
            z: r.i32()?,
        });
    }
    r.finish()?;
    Ok(out)
}

/// A spawn point as bytes: empty for none, else x, y, z as `i32`.
#[must_use]
pub fn encode_spawn(spawn: Option<(i32, i32, i32)>) -> Vec<u8> {
    spawn.map_or_else(Vec::new, |(x, y, z)| {
        [x, y, z].iter().flat_map(|v| v.to_le_bytes()).collect()
    })
}

/// Reads a spawn point from [`encode_spawn`] bytes.
///
/// # Errors
///
/// Fails if the length is neither 0 nor 12.
pub fn decode_spawn(bytes: &[u8]) -> Result<Option<(i32, i32, i32)>, WorldError> {
    if bytes.is_empty() {
        return Ok(None);
    }
    let mut r = Reader::new(bytes);
    let p = (r.i32()?, r.i32()?, r.i32()?);
    r.finish()?;
    Ok(Some(p))
}
