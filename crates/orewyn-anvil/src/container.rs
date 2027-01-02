//! Anvil's own region files (`.mca`) as a [`RegionContainer`]. Linear (`.linear`) holds the
//! same chunk NBT, and only the two containers know the difference. The caller hands the
//! storage the [`RegionFormat`] to use.

use std::path::Path;

use orewyn_storage::region::StagedChunk;
pub use orewyn_storage::region::{Access, RegionContainer, RegionFormat};

use crate::compression::{Compression, PackedChunk};
use crate::error::AnvilError;
use crate::region::{ChunkData, RegionFile};

impl RegionFile {
    /// Java Edition's `r.<x>.<z>.mca`.
    pub const FORMAT: RegionFormat = RegionFormat {
        extension: "mca",
        rewrites_whole: false,
        takes_packed: true,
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

    fn read_packed(&mut self, x: i32, z: i32) -> Result<Option<PackedChunk>, AnvilError> {
        Self::read_packed(self, x, z)
    }

    fn write_chunks(
        &mut self,
        chunks: &[ChunkData<'_>],
        compression: Compression,
        timestamp: u32,
    ) -> Result<(), AnvilError> {
        Self::write_chunks(self, chunks, compression, timestamp)
    }

    fn write_packed(
        &mut self,
        chunks: &[ChunkData<'_>],
        compression: Compression,
        timestamp: u32,
    ) -> Result<(), AnvilError> {
        Self::write_packed(self, chunks, compression, timestamp)
    }

    fn stage_packed(
        &mut self,
        chunks: &[ChunkData<'_>],
        compression: Compression,
        timestamp: u32,
        staged: &mut Vec<StagedChunk>,
    ) -> Result<(), AnvilError> {
        Self::stage_packed(self, chunks, compression, timestamp, staged)
    }

    fn stage_delete(
        &mut self,
        x: i32,
        z: i32,
        staged: &mut Vec<StagedChunk>,
    ) -> Result<(), AnvilError> {
        Self::stage_delete(self, x, z, staged)
    }

    fn commit(&mut self, staged: Vec<StagedChunk>) -> Result<(), AnvilError> {
        Self::commit(self, staged)
    }

    fn discard(&mut self, staged: Vec<StagedChunk>) {
        Self::discard(self, staged);
    }

    fn delete_chunk(&mut self, x: i32, z: i32) -> Result<(), AnvilError> {
        Self::delete_chunk(self, x, z)
    }

    fn held_bytes(&self) -> usize {
        // Only the header stays in memory.
        0
    }

    fn chunk_name(&self, x: i32, z: i32) -> String {
        Self::chunk_name(self, x, z)
    }
}
