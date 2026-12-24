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

/// Chunk positions as bytes: a count, then x and z of each.
#[must_use]
pub fn encode_positions(list: &[ChunkPos]) -> Vec<u8> {
    let mut out = u32::try_from(list.len())
        .unwrap_or(u32::MAX)
        .to_le_bytes()
        .to_vec();
    for p in list {
        out.extend(p.x.to_le_bytes());
        out.extend(p.z.to_le_bytes());
    }
    out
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

/// Chunks as bytes: a count, then for each the chunk bytes.
#[must_use]
pub fn encode_chunk_list(list: &[Vec<u8>]) -> Vec<u8> {
    let mut out = u32::try_from(list.len())
        .unwrap_or(u32::MAX)
        .to_le_bytes()
        .to_vec();
    for c in list {
        put_blob(&mut out, c);
    }
    out
}

/// Reads chunks from [`encode_chunk_list`] bytes.
///
/// # Errors
///
/// Fails on bytes that end early or have a wrong count.
pub fn decode_chunk_list(bytes: &[u8]) -> Result<Vec<Vec<u8>>, WorldError> {
    let mut r = Reader::new(bytes);
    let mut out = Vec::new();
    for _ in 0..r.count(4)? {
        out.push(r.blob()?.to_vec());
    }
    r.finish()?;
    Ok(out)
}

/// The answer of a storage `load`: for each asked chunk, its bytes or none.
#[must_use]
pub fn encode_loaded(list: &[Option<Vec<u8>>]) -> Vec<u8> {
    let mut out = u32::try_from(list.len())
        .unwrap_or(u32::MAX)
        .to_le_bytes()
        .to_vec();
    for c in list {
        match c {
            None => out.push(0),
            Some(c) => {
                out.push(1);
                put_blob(&mut out, c);
            }
        }
    }
    out
}

/// Reads a storage `load` answer.
///
/// # Errors
///
/// Fails on bytes that end early, a wrong tag or a wrong count.
pub fn decode_loaded(bytes: &[u8]) -> Result<Vec<Option<Vec<u8>>>, WorldError> {
    let mut r = Reader::new(bytes);
    let mut out = Vec::new();
    for _ in 0..r.count(1)? {
        out.push(match r.u8()? {
            0 => None,
            1 => Some(r.blob()?.to_vec()),
            _ => return Err(WorldError::Malformed("unknown presence tag")),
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

/// What a storage knows about a world when it opens: the seed and the spawn point it kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorldMeta {
    /// The seed that storage keeps (in `level.dat`), if it has one.
    pub seed: Option<i64>,
    /// The spawn point that storage keeps, if it has one.
    pub spawn: Option<(i32, i32, i32)>,
}

impl WorldMeta {
    /// The bytes: a flags byte (1 seed, 2 spawn), then the seed as `i64`, then the spawn as three `i32`.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![u8::from(self.seed.is_some()) | (u8::from(self.spawn.is_some()) << 1)];
        out.extend(self.seed.unwrap_or(0).to_le_bytes());
        out.extend(encode_spawn(Some(self.spawn.unwrap_or((0, 0, 0)))));
        out
    }

    /// Reads [`WorldMeta::encode`] bytes.
    ///
    /// # Errors
    ///
    /// Fails on bytes that end early or have unknown flags.
    pub fn decode(bytes: &[u8]) -> Result<Self, WorldError> {
        let mut r = Reader::new(bytes);
        let flags = r.u8()?;
        if flags > 3 {
            return Err(WorldError::Malformed("unknown world meta flags"));
        }
        let seed = r.i64()?;
        let spawn = (r.i32()?, r.i32()?, r.i32()?);
        r.finish()?;
        Ok(Self {
            seed: (flags & 1 != 0).then_some(seed),
            spawn: (flags & 2 != 0).then_some(spawn),
        })
    }
}
