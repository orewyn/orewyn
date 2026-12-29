//! Reading chunks.

use std::path::{Path, PathBuf};

use std::io::{Read, Seek, SeekFrom};

use crate::wire::NbtCompound;

use super::{EXTERNAL, REGION_CHUNKS, RegionFile, SECTOR_BYTES, parse_name, slot};
use crate::compression::{Compression, MAX_DECOMPRESSED, PackedChunk};
use crate::error::AnvilError;

/// Reads a chunk's `.mcc` file. A file larger than a chunk may decompress to
/// is refused before it is read, so a world cannot make the instance read a
/// file of any size into memory.
fn read_external(path: &Path, what: &str) -> Result<Vec<u8>, AnvilError> {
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

/// The `.mcc` file of the chunk `(x, z)` of the region file at `path`.
fn external_file(path: &Path, (rx, rz): (i32, i32), x: i32, z: i32) -> PathBuf {
    let name = format!(
        "c.{}.{}.mcc",
        rx * REGION_CHUNKS + x,
        rz * REGION_CHUNKS + z
    );
    path.with_file_name(name)
}

/// The `.mcc` files that the region file at `path` may have. None for another file.
pub(crate) fn external_files(path: &Path) -> impl Iterator<Item = PathBuf> {
    let region = parse_name(path).ok();
    region.into_iter().flat_map(move |region| {
        (0..REGION_CHUNKS)
            .flat_map(|z| (0..REGION_CHUNKS).map(move |x| (x, z)))
            .map(move |(x, z)| external_file(path, region, x, z))
    })
}

impl RegionFile {
    /// Reads and decompresses the chunk at `(x, z)`: the NBT bytes.
    ///
    /// # Errors
    ///
    /// Fails if the chunk's entry, data or compression is invalid.
    pub fn read_chunk(&mut self, x: i32, z: i32) -> Result<Option<Vec<u8>>, AnvilError> {
        let Some(packed) = self.read_packed(x, z)? else {
            return Ok(None);
        };
        packed.unpack(&self.chunk_name(x, z)).map(Some)
    }

    /// Reads the chunk at `(x, z)` as the file holds it.
    pub(crate) fn read_packed(
        &mut self,
        x: i32,
        z: i32,
    ) -> Result<Option<PackedChunk>, AnvilError> {
        let i = slot(x, z)?;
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
        Ok(Some(PackedChunk {
            compression,
            data: payload,
        }))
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

    pub(crate) fn chunk_name(&self, x: i32, z: i32) -> String {
        let (rx, rz) = self.region;
        format!(
            "{}: chunk ({}, {})",
            self.path.display(),
            rx * REGION_CHUNKS + x,
            rz * REGION_CHUNKS + z
        )
    }

    pub(super) fn external_path(&self, x: i32, z: i32) -> PathBuf {
        external_file(&self.path, self.region, x, z)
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
