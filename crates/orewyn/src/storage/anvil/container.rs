//! The region file formats of a world folder. Anvil (`.mca`) and Linear (`.linear`) hold the
//! same chunk NBT, so only [`RegionContainer`] and its two implementations know the difference.

use std::path::Path;

pub use orewyn_storage::region::RegionContainer;

use crate::storage::anvil::compression::Compression;
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::linear::LinearRegion;
use crate::storage::anvil::region::{ChunkData, RegionFile};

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
