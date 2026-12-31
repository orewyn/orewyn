//! A chunk that is held packed
//! ([ADR-0537](../../../../docs/adr/ADR-0537-a-chunk-nobody-uses-is-held-packed.md)).

use orewyn_shared::world::codec::{decode_bulk, encode_bulk};
use orewyn_shared::world::{Chunk, ChunkLight, Heightmaps, Status};

use crate::wire::zstd;

/// A chunk in its packed form: the containers of its sections, its heightmaps and its light as
/// zstd bytes, and everything else as the typed value that it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackedChunk {
    /// The chunk without what `bytes` holds.
    rest: Chunk,
    bytes: Vec<u8>,
    /// How long `bytes` is unpacked.
    len: usize,
}

impl PackedChunk {
    /// Packs a chunk.
    ///
    /// # Errors
    ///
    /// zstd fails, for example when memory runs out.
    pub fn new(mut chunk: Chunk) -> Result<Self, String> {
        let bulk = encode_bulk(&chunk);
        let mut bytes = zstd::compress_at(&bulk, zstd::FAST).map_err(|e| e.to_string())?;
        bytes.shrink_to_fit();
        chunk.sections = Vec::new();
        chunk.heightmaps = Heightmaps::default();
        chunk.light = ChunkLight {
            sky: Vec::new(),
            block: Vec::new(),
        }
        .into();
        Ok(Self {
            rest: chunk,
            bytes,
            len: bulk.len(),
        })
    }

    /// How far the chunk had come.
    #[must_use]
    pub fn status(&self) -> Status {
        self.rest.status
    }

    /// The chunk as it was packed.
    ///
    /// # Errors
    ///
    /// Bytes that do not unpack, which is a defect of Orewyn.
    pub fn unpack(&self) -> Result<Chunk, String> {
        let bulk = zstd::decompress(&self.bytes, self.len).map_err(|e| e.to_string())?;
        let mut chunk = self.rest.clone();
        decode_bulk(&bulk, &mut chunk).map_err(|e| e.to_string())?;
        Ok(chunk)
    }
}
