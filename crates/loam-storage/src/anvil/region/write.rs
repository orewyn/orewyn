//! Writing chunks: new data goes to free sectors, then one header entry
//! swaps to it, so a crash leaves either the old chunk or the new one.

use std::fs;
use std::io::{Seek, SeekFrom, Write};

use super::{ENTRIES, EXTERNAL, RegionFile, SECTOR_BYTES, index};
use crate::anvil::compression::Compression;
use crate::anvil::error::AnvilError;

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
        let Some(i) = index(x, z) else {
            return Err(AnvilError::Invalid(format!(
                "chunk ({x}, {z}) is not in a region"
            )));
        };
        let payload = compression.compress(nbt);
        let sectors = (payload.len() + 5).div_ceil(SECTOR_BYTES);
        let external = sectors >= MAX_INLINE_SECTORS;
        let mut buffer = Vec::new();
        if external {
            buffer.extend_from_slice(&1u32.to_be_bytes());
            buffer.push(compression.id() | EXTERNAL);
        } else {
            let length = u32::try_from(payload.len() + 1).unwrap_or(u32::MAX);
            buffer.extend_from_slice(&length.to_be_bytes());
            buffer.push(compression.id());
            buffer.extend_from_slice(&payload);
        }
        let count = buffer.len().div_ceil(SECTOR_BYTES);
        buffer.resize(count * SECTOR_BYTES, 0);
        if external {
            // The `.mcc` file is replaced whole, through a temporary file.
            let path = self.external_path(x, z);
            let tmp = path.with_extension("mcc.tmp");
            fs::write(&tmp, &payload).map_err(|e| AnvilError::io(&tmp, e))?;
            fs::rename(&tmp, &path).map_err(|e| AnvilError::io(&path, e))?;
        }
        let old = self.valid_entry(i);
        let offset = self.sectors.allocate(count);
        self.write_at(offset * SECTOR_BYTES, &buffer)?;
        self.sync()?;
        let location = u32::try_from(offset << 8 | count).map_err(|_| {
            AnvilError::corrupt(self.chunk_name(x, z), "the region file is too large")
        })?;
        self.set_entry(i, location, timestamp)?;
        if let Some((o, c)) = old {
            self.sectors.free(o, c);
        }
        if !external && old.is_some() {
            // The chunk may have been external before.
            let _ = fs::remove_file(self.external_path(x, z));
        }
        Ok(())
    }

    /// Removes the chunk at `(x, z)`, if stored.
    ///
    /// # Errors
    ///
    /// Fails if the coordinates are outside the region or the header write fails.
    pub fn delete_chunk(&mut self, x: i32, z: i32) -> Result<(), AnvilError> {
        let Some(i) = index(x, z) else {
            return Err(AnvilError::Invalid(format!(
                "chunk ({x}, {z}) is not in a region"
            )));
        };
        let old = self.valid_entry(i);
        self.set_entry(i, 0, 0)?;
        if let Some((o, c)) = old {
            self.sectors.free(o, c);
        }
        let _ = fs::remove_file(self.external_path(x, z));
        Ok(())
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
        self.sync()?;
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
            .map_err(|e| AnvilError::io(&self.path, e))
    }
}
