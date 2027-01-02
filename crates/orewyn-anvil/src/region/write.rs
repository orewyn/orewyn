//! Writing chunks: new data goes to free sectors, then one header entry
//! swaps to it, so a crash leaves either the old chunk or the new one.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Seek, SeekFrom, Write};

use super::{ChunkData, ENTRIES, EXTERNAL, RegionFile, SECTOR_BYTES, StagedChunk, slot};
use crate::compression::Compression;
use crate::error::AnvilError;
use orewyn_storage::file::write_atomic;

/// A chunk of this many sectors or more goes to a `.mcc` file.
const MAX_INLINE_SECTORS: usize = 256;

impl RegionFile {
    /// Writes the chunk at `(x, z)`: `nbt` is the uncompressed named-root NBT.
    ///
    /// # Errors
    ///
    /// Fails if the coordinates are outside the region or a write fails. On
    /// failure the old chunk is still stored.
    pub fn write_chunk(
        &mut self,
        x: i32,
        z: i32,
        nbt: &[u8],
        compression: Compression,
        timestamp: u32,
    ) -> Result<(), AnvilError> {
        self.write_chunks(&[(x, z, nbt)], compression, timestamp)
    }

    /// Writes many chunks of this region, as [`Self::write_chunk`] does one, with two syncs
    /// for all of them. A crash leaves each chunk old or new. A chunk that is listed twice
    /// gets its last data.
    ///
    /// # Errors
    ///
    /// Fails if coordinates are outside the region or a write fails. No header entry has
    /// changed unless every chunk's data is on disk.
    pub fn write_chunks(
        &mut self,
        chunks: &[ChunkData<'_>],
        compression: Compression,
        timestamp: u32,
    ) -> Result<(), AnvilError> {
        let packed: Vec<_> = chunks
            .iter()
            .map(|&(x, z, nbt)| (x, z, compression.compress(nbt)))
            .collect();
        let packed: Vec<ChunkData<'_>> = packed
            .iter()
            .map(|(x, z, data)| (*x, *z, data.as_slice()))
            .collect();
        self.write_packed(&packed, compression, timestamp)
    }

    /// [`Self::write_chunks`] with data that is already compressed with `compression`.
    pub(crate) fn write_packed(
        &mut self,
        chunks: &[ChunkData<'_>],
        compression: Compression,
        timestamp: u32,
    ) -> Result<(), AnvilError> {
        let mut staged = Vec::new();
        self.stage_packed(chunks, compression, timestamp, &mut staged)?;
        self.commit(staged)
    }

    /// Writes the data of chunks to free sectors, without pointing the header at it. A chunk
    /// that is listed twice gets its last data.
    pub(crate) fn stage_packed(
        &mut self,
        chunks: &[ChunkData<'_>],
        compression: Compression,
        timestamp: u32,
        staged: &mut Vec<StagedChunk>,
    ) -> Result<(), AnvilError> {
        let mut latest = BTreeMap::new();
        for &(x, z, data) in chunks {
            latest.insert(slot(x, z)?, (x, z, data));
        }
        for (i, (x, z, data)) in latest {
            staged.push(self.stage(i, (x, z), data, compression, timestamp)?);
        }
        Ok(())
    }

    /// Notes the removal of the chunk at `(x, z)`, if stored.
    pub(crate) fn stage_delete(
        &self,
        x: i32,
        z: i32,
        staged: &mut Vec<StagedChunk>,
    ) -> Result<(), AnvilError> {
        let index = slot(x, z)?;
        if self.locations.get(index).is_some_and(|l| *l != 0) {
            staged.push(StagedChunk {
                index,
                position: (x, z),
                location: 0,
                timestamp: 0,
                old: self.valid_entry(index),
                inline: true,
            });
        }
        Ok(())
    }

    /// Points the header at what was staged, with two syncs for all of it: one before, so that
    /// the data is on disk, and one after.
    pub(crate) fn commit(&mut self, staged: Vec<StagedChunk>) -> Result<(), AnvilError> {
        if staged.is_empty() {
            return Ok(());
        }
        self.sync()?;
        for chunk in &staged {
            self.set_entry(chunk.index, chunk.location, chunk.timestamp)?;
        }
        self.sync()?;
        // Old sectors are free only once no header entry on disk points at them.
        for chunk in staged {
            if let Some((offset, count)) = chunk.old {
                self.sectors.free(offset, count);
                if chunk.inline {
                    // The chunk may have been external before.
                    let (x, z) = chunk.position;
                    let _ = fs::remove_file(self.external_path(x, z));
                }
            }
        }
        Ok(())
    }

    /// Frees the sectors of staged chunks that no header entry will point at.
    pub(crate) fn discard(&mut self, staged: Vec<StagedChunk>) {
        for chunk in staged {
            let offset = usize::try_from(chunk.location >> 8).unwrap_or(0);
            let count = usize::try_from(chunk.location & 0xFF).unwrap_or(0);
            if count > 0 {
                self.sectors.free(offset, count);
            }
        }
    }

    /// Writes a chunk's data to free sectors, without pointing the header at it.
    fn stage(
        &mut self,
        index: usize,
        (x, z): (i32, i32),
        payload: &[u8],
        compression: Compression,
        timestamp: u32,
    ) -> Result<StagedChunk, AnvilError> {
        let sectors = (payload.len() + 5).div_ceil(SECTOR_BYTES);
        let external = sectors >= MAX_INLINE_SECTORS;
        let mut buffer = std::mem::take(&mut self.buffer);
        buffer.clear();
        if external {
            buffer.extend_from_slice(&1u32.to_be_bytes());
            buffer.push(compression.id() | EXTERNAL);
            // The `.mcc` file is replaced whole, and is on disk before the header names it.
            let path = self.external_path(x, z);
            write_atomic(&path, payload).map_err(|e| AnvilError::io(&path, e))?;
        } else {
            let length = u32::try_from(payload.len() + 1).unwrap_or(u32::MAX);
            buffer.extend_from_slice(&length.to_be_bytes());
            buffer.push(compression.id());
            buffer.extend_from_slice(payload);
        }
        let count = buffer.len().div_ceil(SECTOR_BYTES);
        buffer.resize(count * SECTOR_BYTES, 0);
        let old = self.valid_entry(index);
        let offset = self.sectors.allocate(count);
        let written = self.write_at(offset * SECTOR_BYTES, &buffer);
        self.buffer = buffer;
        written?;
        let location = u32::try_from(offset << 8 | count).map_err(|_| {
            AnvilError::corrupt(self.chunk_name(x, z), "the region file is too large")
        })?;
        Ok(StagedChunk {
            index,
            position: (x, z),
            location,
            timestamp,
            old,
            inline: !external,
        })
    }

    /// Removes the chunk at `(x, z)`, if stored.
    ///
    /// # Errors
    ///
    /// Fails if the coordinates are outside the region or the header write fails.
    pub fn delete_chunk(&mut self, x: i32, z: i32) -> Result<(), AnvilError> {
        let mut staged = Vec::new();
        self.stage_delete(x, z, &mut staged)?;
        self.commit(staged)
    }

    /// Pads a new or short file to the two header sectors.
    pub(super) fn ensure_header(&mut self) -> Result<(), AnvilError> {
        let zeros = vec![0u8; 2 * SECTOR_BYTES];
        self.write_at(0, &zeros)?;
        self.locations = vec![0; ENTRIES];
        self.timestamps = vec![0; ENTRIES];
        Ok(())
    }

    fn set_entry(&mut self, i: usize, location: u32, timestamp: u32) -> Result<(), AnvilError> {
        self.write_at(i * 4, &location.to_be_bytes())?;
        self.write_at(SECTOR_BYTES + i * 4, &timestamp.to_be_bytes())?;
        if let Some(slot) = self.locations.get_mut(i) {
            *slot = location;
        }
        if let Some(slot) = self.timestamps.get_mut(i) {
            *slot = timestamp;
        }
        Ok(())
    }

    fn write_at(&mut self, at: usize, bytes: &[u8]) -> Result<(), AnvilError> {
        let start = u64::try_from(at).unwrap_or(u64::MAX);
        self.file
            .seek(SeekFrom::Start(start))
            .and_then(|_| self.file.write_all(bytes))
            .map_err(|e| AnvilError::io(&self.path, e))?;
        self.len = self
            .len
            .max(start + u64::try_from(bytes.len()).unwrap_or(0));
        Ok(())
    }

    fn sync(&self) -> Result<(), AnvilError> {
        self.file
            .sync_data()
            .map_err(|e| AnvilError::io(&self.path, e))?;
        #[cfg(test)]
        orewyn_storage::trace::record(orewyn_storage::trace::Step::SyncData(self.path.clone()));
        Ok(())
    }
}
