//! Reading chunks.

use std::path::PathBuf;

use std::io::{Read, Seek, SeekFrom};

use crate::protocol::NbtCompound;

use super::{EXTERNAL, REGION_CHUNKS, RegionFile, SECTOR_BYTES, index};
use crate::storage::anvil::compression::{Compression, MAX_DECOMPRESSED};
use crate::storage::anvil::error::AnvilError;

/// Reads a chunk's `.mcc` file. A file larger than a chunk may decompress to
/// is refused before it is read, so a world cannot make the instance read a
/// file of any size into memory.
fn read_external(path: &std::path::Path, what: &str) -> Result<Vec<u8>, AnvilError> {
    let limit = u64::try_from(MAX_DECOMPRESSED).unwrap_or(u64::MAX);
    let file = std::fs::File::open(path).map_err(|e| AnvilError::io(path, e))?;
    let len = file.metadata().map_err(|e| AnvilError::io(path, e))?.len();
    if len > limit {
        return Err(AnvilError::corrupt(
            what,
            format!("the external chunk file has {len} bytes, over the limit of {limit}"),
        ));
    }
    let mut data = Vec::new();
    // The limit again: the file can grow between the two calls.
    file.take(limit)
        .read_to_end(&mut data)
        .map_err(|e| AnvilError::io(path, e))?;
    Ok(data)
}

impl RegionFile {
    /// Reads and decompresses the chunk at `(x, z)`: the NBT bytes.
    ///
    /// # Errors
    ///
    /// Fails if the chunk's entry, data or compression is invalid.
    pub fn read_chunk(&mut self, x: i32, z: i32) -> Result<Option<Vec<u8>>, AnvilError> {
        let Some(i) = index(x, z) else {
            return Err(AnvilError::Invalid(format!(
                "chunk ({x}, {z}) is not in a region"
            )));
        };
        if self.locations.get(i).is_none_or(|l| *l == 0) {
            return Ok(None);
        }
        let what = self.chunk_name(x, z);
        let Some((offset, count)) = self.valid_entry(i) else {
            return Err(AnvilError::corrupt(
                what,
                "the header entry points outside the file",
            ));
        };
        let mut head = [0u8; 5];
        self.read_at(offset * SECTOR_BYTES, &mut head)?;
        let length = usize::try_from(u32::from_be_bytes([head[0], head[1], head[2], head[3]]))
            .unwrap_or(usize::MAX);
        if length == 0 || length > count * SECTOR_BYTES - 4 {
            return Err(AnvilError::corrupt(
                what,
                format!("bad chunk length {length}"),
            ));
        }
        let type_byte = head[4];
        let external = type_byte & EXTERNAL != 0;
        let compression = Compression::from_id(type_byte & !EXTERNAL).ok_or_else(|| {
            AnvilError::UnsupportedCompression {
                what: what.clone(),
                id: type_byte & !EXTERNAL,
            }
        })?;
        let payload = if external {
            read_external(&self.external_path(x, z), &what)?
        } else {
            let mut data = vec![0u8; length - 1];
            self.read_at(offset * SECTOR_BYTES + 5, &mut data)?;
            data
        };
        compression.decompress(&payload, &what).map(Some)
    }

    /// Reads the chunk at `(x, z)` as NBT.
    ///
    /// # Errors
    ///
    /// Fails like [`Self::read_chunk`], or if the NBT is malformed.
    pub fn read_nbt(&mut self, x: i32, z: i32) -> Result<Option<NbtCompound>, AnvilError> {
        let Some(bytes) = self.read_chunk(x, z)? else {
            return Ok(None);
        };
        let mut input = bytes.as_slice();
        NbtCompound::decode_named(&mut input)
            .map(|(_, nbt)| Some(nbt))
            .map_err(|e| AnvilError::Nbt {
                what: self.chunk_name(x, z),
                reason: e.to_string(),
            })
    }

    pub(in crate::storage::anvil) fn chunk_name(&self, x: i32, z: i32) -> String {
        let (rx, rz) = self.region;
        format!(
            "{}: chunk ({}, {})",
            self.path.display(),
            rx * REGION_CHUNKS + x,
            rz * REGION_CHUNKS + z
        )
    }

    pub(super) fn external_path(&self, x: i32, z: i32) -> PathBuf {
        let (rx, rz) = self.region;
        let name = format!(
            "c.{}.{}.mcc",
            rx * REGION_CHUNKS + x,
            rz * REGION_CHUNKS + z
        );
        self.path.with_file_name(name)
    }

    fn read_at(&mut self, at: usize, buf: &mut [u8]) -> Result<(), AnvilError> {
        let io = |e| AnvilError::io(&self.path, e);
        let at = u64::try_from(at).unwrap_or(u64::MAX);
        self.file.seek(SeekFrom::Start(at)).map_err(io)?;
        self.file
            .read_exact(buf)
            .map_err(|e| AnvilError::io(&self.path, e))
    }
}
