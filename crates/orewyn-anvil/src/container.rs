//! Anvil's own region files (`.mca`) as a [`RegionContainer`]. Linear (`.linear`) holds the
//! same chunk NBT, and only the two containers know the difference. The caller hands the
//! storage the [`RegionFormat`] to use.

use std::path::Path;

pub use orewyn_storage::region::{Access, RegionContainer, RegionFormat};

use crate::compression::Compression;
use crate::error::AnvilError;
use crate::region::{ChunkData, RegionFile};

impl RegionFile {
    /// Java Edition's `r.<x>.<z>.mca`.
    pub const FORMAT: RegionFormat = RegionFormat {
        extension: "mca",
        rewrites_whole: false,
        open,
    };
}

fn open(path: &Path, access: Access) -> Result<Box<dyn RegionContainer>, AnvilError> {
    Ok(match access {
        Access::Create => Box::new(RegionFile::open_or_create(path)?),
        Access::Write => Box::new(RegionFile::open(path)?),
        Access::ReadOnly => Box::new(RegionFile::open_read_only(path)?),
    })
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
