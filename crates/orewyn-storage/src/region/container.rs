//! What a region file does, whatever its format: each format implements this trait, so that
//! the code above it does not know the difference.

use std::fmt::Debug;

use orewyn_model::wire::NbtCompound;

use super::{Compression, RegionError};

/// A chunk to write: its `x` and `z` and its uncompressed named-root NBT.
pub type ChunkData<'a> = (i32, i32, &'a [u8]);

/// A chunk as a region file holds it, which unpacks without the file.
#[derive(Debug, Clone)]
pub struct PackedChunk {
    /// How `data` is compressed.
    pub compression: Compression,
    /// The compressed NBT.
    pub data: Vec<u8>,
}

impl PackedChunk {
    /// The uncompressed named-root NBT. `what` names the chunk in errors.
    ///
    /// # Errors
    ///
    /// As [`Compression::decompress`].
    pub fn unpack(self, what: &str) -> Result<Vec<u8>, RegionError> {
        match self.compression {
            Compression::None => Ok(self.data),
            other => other.decompress(&self.data, what),
        }
    }
}

/// A change of one chunk whose data is on the way to the disk and that the file does not name
/// yet ([`RegionContainer::stage_packed`]). What a format needs to name it, and no more.
#[derive(Debug, Clone, Copy)]
pub struct StagedChunk {
    /// The chunk's place in the file's table.
    pub index: usize,
    /// The chunk's position inside the region.
    pub position: (i32, i32),
    /// The new table entry; 0 removes the chunk.
    pub location: u32,
    /// The time of the change, for the table of times.
    pub timestamp: u32,
    /// The space of the data that the table names now.
    pub old: Option<(usize, usize)>,
    /// Whether the new data, if any, is in the file itself and not in one beside it.
    pub inline: bool,
}

/// One region of 32 by 32 chunks in a file. Positions are inside the region, each in `0..32`.
pub trait RegionContainer: Debug + Send {
    /// The stored chunks.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read.
    fn chunks(&mut self) -> Result<Vec<(i32, i32)>, RegionError>;

    /// A chunk as the file holds it, or `None` if it is not stored. A caller that shares
    /// the file unpacks it after it has let the file go.
    ///
    /// # Errors
    ///
    /// Fails if the chunk is invalid.
    fn read_packed(&mut self, x: i32, z: i32) -> Result<Option<PackedChunk>, RegionError>;

    /// The uncompressed named-root NBT of a chunk, or `None` if it is not stored.
    ///
    /// # Errors
    ///
    /// Fails if the chunk is invalid.
    fn read_chunk(&mut self, x: i32, z: i32) -> Result<Option<Vec<u8>>, RegionError> {
        let Some(packed) = self.read_packed(x, z)? else {
            return Ok(None);
        };
        packed.unpack(&self.chunk_name(x, z)).map(Some)
    }

    /// Stores chunks. Returns when they are on disk; a crash leaves each chunk old or new.
    /// `compression` is how Anvil compresses each chunk; Linear has its own.
    ///
    /// # Errors
    ///
    /// Fails if a position is outside the region or a write fails.
    fn write_chunks(
        &mut self,
        chunks: &[ChunkData<'_>],
        compression: Compression,
        timestamp: u32,
    ) -> Result<(), RegionError>;

    /// [`Self::write_chunks`] with data that the caller compressed with `compression`, which
    /// only a format with [`RegionFormat::takes_packed`](super::RegionFormat::takes_packed)
    /// is given. The others compress for themselves.
    ///
    /// # Errors
    ///
    /// As [`Self::write_chunks`].
    fn write_packed(
        &mut self,
        chunks: &[ChunkData<'_>],
        compression: Compression,
        timestamp: u32,
    ) -> Result<(), RegionError> {
        self.write_chunks(chunks, compression, timestamp)
    }

    /// [`Self::write_packed`] in two parts, so that many calls share the syncs of one
    /// [`Self::commit`]: writes the data and notes in `staged` what is left to do. The
    /// chunks read as before until then. The default writes them at once, which suits a
    /// format that rewrites the file whole and is given all its chunks in one call.
    ///
    /// # Errors
    ///
    /// As [`Self::write_chunks`].
    fn stage_packed(
        &mut self,
        chunks: &[ChunkData<'_>],
        compression: Compression,
        timestamp: u32,
        _staged: &mut Vec<StagedChunk>,
    ) -> Result<(), RegionError> {
        self.write_packed(chunks, compression, timestamp)
    }

    /// [`Self::delete_chunk`] as [`Self::stage_packed`] writes. The default removes at once.
    ///
    /// # Errors
    ///
    /// As [`Self::delete_chunk`].
    fn stage_delete(
        &mut self,
        x: i32,
        z: i32,
        _staged: &mut Vec<StagedChunk>,
    ) -> Result<(), RegionError> {
        self.delete_chunk(x, z)
    }

    /// Makes the staged changes visible. Returns when they are on disk; a crash leaves each
    /// chunk old or new.
    ///
    /// # Errors
    ///
    /// Fails if a write or a sync fails.
    fn commit(&mut self, _staged: Vec<StagedChunk>) -> Result<(), RegionError> {
        Ok(())
    }

    /// Gives back the space of staged changes that will not be committed.
    fn discard(&mut self, _staged: Vec<StagedChunk>) {}

    /// Removes a chunk, if stored.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or written.
    fn delete_chunk(&mut self, x: i32, z: i32) -> Result<(), RegionError>;

    /// The bytes of chunk data that the open region keeps in memory.
    fn held_bytes(&self) -> usize;

    /// The file and chunk, for an error message.
    fn chunk_name(&self, x: i32, z: i32) -> String;

    /// Reads the chunk at `(x, z)` as NBT.
    ///
    /// # Errors
    ///
    /// Fails like [`Self::read_chunk`], or if the NBT is malformed.
    fn read_nbt(&mut self, x: i32, z: i32) -> Result<Option<NbtCompound>, RegionError> {
        let Some(bytes) = self.read_chunk(x, z)? else {
            return Ok(None);
        };
        NbtCompound::decode_named(&mut bytes.as_slice())
            .map(|(_, nbt)| Some(nbt))
            .map_err(|e| RegionError::Nbt {
                what: self.chunk_name(x, z),
                reason: e.to_string(),
            })
    }
}
