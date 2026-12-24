//! What a region file does, whatever its format: Anvil (`.mca`) and Linear (`.linear`) hold the
//! same chunk NBT, so only this trait and its two implementations know the difference.

use std::fmt::Debug;
use std::path::Path;

use crate::protocol::NbtCompound;

use crate::storage::anvil::compression::Compression;
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::linear::LinearRegion;
use crate::storage::anvil::region::{ChunkData, RegionFile};

/// One region of 32 by 32 chunks in a file. Positions are inside the region, each in `0..32`.
pub trait RegionContainer: Debug + Send {
    /// The stored chunks.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read.
    fn chunks(&mut self) -> Result<Vec<(i32, i32)>, AnvilError>;

    /// The uncompressed named-root NBT of a chunk, or `None` if it is not stored.
    ///
    /// # Errors
    ///
    /// Fails if the chunk is invalid.
    fn read_chunk(&mut self, x: i32, z: i32) -> Result<Option<Vec<u8>>, AnvilError>;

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
    ) -> Result<(), AnvilError>;

    /// Removes a chunk, if stored.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or written.
    fn delete_chunk(&mut self, x: i32, z: i32) -> Result<(), AnvilError>;

    /// The bytes of chunk data that the open region keeps in memory.
    fn held_bytes(&self) -> usize;

    /// The file and chunk, for an error message.
    fn chunk_name(&self, x: i32, z: i32) -> String;

    /// Reads the chunk at `(x, z)` as NBT.
    ///
    /// # Errors
    ///
    /// Fails like [`Self::read_chunk`], or if the NBT is malformed.
    fn read_nbt(&mut self, x: i32, z: i32) -> Result<Option<NbtCompound>, AnvilError> {
        let Some(bytes) = self.read_chunk(x, z)? else {
            return Ok(None);
        };
        NbtCompound::decode_named(&mut bytes.as_slice())
            .map(|(_, nbt)| Some(nbt))
            .map_err(|e| AnvilError::Nbt {
                what: self.chunk_name(x, z),
                reason: e.to_string(),
            })
    }
}

/// The format of the terrain region files of a world.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RegionFormat {
    /// Java Edition's `r.<x>.<z>.mca`.
    #[default]
    Anvil,
    /// Linear's `r.<x>.<z>.linear`.
    Linear,
}

/// How a region file is opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Access {
    Create,
    Write,
    ReadOnly,
}

impl RegionFormat {
    /// The file name extension.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Anvil => "mca",
            Self::Linear => "linear",
        }
    }

    /// The other format.
    pub(crate) const fn other(self) -> Self {
        match self {
            Self::Anvil => Self::Linear,
            Self::Linear => Self::Anvil,
        }
    }

    /// The format that the extension of `path` names.
    pub(crate) fn of(path: &Path) -> Option<Self> {
        let extension = path.extension()?;
        [Self::Anvil, Self::Linear]
            .into_iter()
            .find(|f| extension == f.extension())
    }

    /// The region coordinates that a file name of this format gives.
    pub(crate) fn region_key(self, name: &str) -> Option<(i32, i32)> {
        let rest = name
            .strip_prefix("r.")?
            .strip_suffix(self.extension())?
            .strip_suffix('.')?;
        let (x, z) = rest.split_once('.')?;
        Some((x.parse().ok()?, z.parse().ok()?))
    }

    /// The file name of a region.
    pub(crate) fn file_name(self, (x, z): (i32, i32)) -> String {
        format!("r.{x}.{z}.{}", self.extension())
    }

    /// Opens the region file at `path`. `Create` accepts a missing file.
    pub(crate) fn open(
        self,
        path: &Path,
        access: Access,
    ) -> Result<Box<dyn RegionContainer>, AnvilError> {
        Ok(match (self, access) {
            (Self::Anvil, Access::Create) => Box::new(RegionFile::open_or_create(path)?),
            (Self::Anvil, Access::Write) => Box::new(RegionFile::open(path)?),
            (Self::Anvil, Access::ReadOnly) => Box::new(RegionFile::open_read_only(path)?),
            // A Linear file is written whole, so opening never writes.
            (Self::Linear, _) => Box::new(LinearRegion::open(path, access == Access::Create)?),
        })
    }
}

impl RegionContainer for RegionFile {
    fn chunks(&mut self) -> Result<Vec<(i32, i32)>, AnvilError> {
        Ok(Self::chunks(self))
    }

    fn read_chunk(&mut self, x: i32, z: i32) -> Result<Option<Vec<u8>>, AnvilError> {
        Self::read_chunk(self, x, z)
    }

    fn write_chunks(
        &mut self,
        chunks: &[ChunkData<'_>],
        compression: Compression,
        timestamp: u32,
    ) -> Result<(), AnvilError> {
        Self::write_chunks(self, chunks, compression, timestamp)
    }

    fn delete_chunk(&mut self, x: i32, z: i32) -> Result<(), AnvilError> {
        if self.has_chunk(x, z) {
            Self::delete_chunk(self, x, z)?;
        }
        Ok(())
    }

    fn held_bytes(&self) -> usize {
        // Only the header stays in memory.
        0
    }

    fn chunk_name(&self, x: i32, z: i32) -> String {
        Self::chunk_name(self, x, z)
    }
}
