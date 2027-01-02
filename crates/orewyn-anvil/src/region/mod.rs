//! One region file (`r.<x>.<z>.mca`): 32 by 32 chunks behind an 8 KiB header.

mod read;
mod sectors;
mod write;

pub(crate) use read::external_files;

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::error::AnvilError;
use orewyn_storage::file::open_no_link;
use sectors::SectorMap;

/// The size of a sector, and of the two header tables.
pub const SECTOR_BYTES: usize = 4096;
pub use orewyn_storage::region::REGION_CHUNKS;
const ENTRIES: usize = 1024;
/// Set in the compression byte when the data is in a `.mcc` file.
const EXTERNAL: u8 = 0x80;

pub use orewyn_storage::region::ChunkData;
use orewyn_storage::region::StagedChunk;

/// An open region file.
#[derive(Debug)]
pub struct RegionFile {
    path: PathBuf,
    file: File,
    /// Region coordinates, from the file name.
    region: (i32, i32),
    locations: Vec<u32>,
    timestamps: Vec<u32>,
    sectors: SectorMap,
    /// The file's length in bytes when it was last measured.
    len: u64,
    /// The sectors of the chunk that is being written, reused from chunk to chunk.
    buffer: Vec<u8>,
}

impl RegionFile {
    /// Opens an existing region file.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or its name is not `r.<x>.<z>.mca`.
    pub fn open(path: &Path) -> Result<Self, AnvilError> {
        let file = open_no_link(OpenOptions::new().read(true).write(true), path)
            .map_err(|e| AnvilError::io(path, e))?;
        Self::from_file(path, file, true)
    }

    /// Opens a region file without write access. A file with a partial header is read as it is.
    ///
    /// # Errors
    ///
    /// As [`RegionFile::open`].
    pub fn open_read_only(path: &Path) -> Result<Self, AnvilError> {
        let file = File::open(path).map_err(|e| AnvilError::io(path, e))?;
        Self::from_file(path, file, false)
    }

    /// Opens a region file, and creates it with an empty header if it is missing.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be created or read.
    pub fn open_or_create(path: &Path) -> Result<Self, AnvilError> {
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        let file = open_no_link(&options, path).map_err(|e| AnvilError::io(path, e))?;
        Self::from_file(path, file, true)
    }

    fn from_file(path: &Path, mut file: File, writable: bool) -> Result<Self, AnvilError> {
        let region = parse_name(path)?;
        let len = file.metadata().map_err(|e| AnvilError::io(path, e))?.len();
        let mut header = vec![0u8; 2 * SECTOR_BYTES];
        file.seek(SeekFrom::Start(0))
            .map_err(|e| AnvilError::io(path, e))?;
        let have = read_up_to(&mut file, &mut header).map_err(|e| AnvilError::io(path, e))?;
        let words: Vec<u32> = header
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_be_bytes(*b))
            .collect();
        let (locations, timestamps) = words.split_at(ENTRIES);
        let mut this = Self {
            path: path.to_owned(),
            file,
            region,
            locations: locations.to_vec(),
            timestamps: timestamps.to_vec(),
            sectors: SectorMap::new(),
            len,
            buffer: Vec::new(),
        };
        if writable && have < header.len() {
            this.ensure_header()?;
        }
        for index in 0..ENTRIES {
            if let Some((offset, count)) = this.valid_entry(index) {
                this.sectors.mark(offset, count);
            }
        }
        Ok(this)
    }

    /// The region's coordinates, as in the file name.
    #[must_use]
    pub const fn region(&self) -> (i32, i32) {
        self.region
    }

    /// Whether the chunk at `(x, z)`, each in `0..32` inside this region, is stored.
    #[must_use]
    pub fn has_chunk(&self, x: i32, z: i32) -> bool {
        index(x, z).is_some_and(|i| self.locations.get(i).is_some_and(|l| *l != 0))
    }

    /// The local coordinates of every stored chunk, in file order.
    #[must_use]
    pub fn chunks(&self) -> Vec<(i32, i32)> {
        (0..REGION_CHUNKS * REGION_CHUNKS)
            .map(|i| (i % REGION_CHUNKS, i / REGION_CHUNKS))
            .filter(|(x, z)| self.has_chunk(*x, *z))
            .collect()
    }

    /// The modification time of a chunk, in seconds since the epoch.
    #[must_use]
    pub fn timestamp(&self, x: i32, z: i32) -> Option<u32> {
        self.timestamps.get(index(x, z)?).copied()
    }

    /// The entry's sector offset and count, if it points inside the file.
    fn valid_entry(&self, index: usize) -> Option<(usize, usize)> {
        let location = *self.locations.get(index)?;
        let offset = usize::try_from(location >> 8).ok()?;
        let count = usize::try_from(location & 0xFF).ok()?;
        if offset < 2 || count == 0 {
            return None;
        }
        let start = u64::try_from(offset * SECTOR_BYTES).ok()?;
        (start < self.len).then_some((offset, count))
    }
}

/// The table index of a chunk, if it is inside the region.
fn index(x: i32, z: i32) -> Option<usize> {
    if !(0..REGION_CHUNKS).contains(&x) || !(0..REGION_CHUNKS).contains(&z) {
        return None;
    }
    usize::try_from(x + z * REGION_CHUNKS).ok()
}

/// [`index`], or the error of a chunk that is not in a region.
fn slot(x: i32, z: i32) -> Result<usize, AnvilError> {
    index(x, z).ok_or_else(|| AnvilError::Invalid(format!("chunk ({x}, {z}) is not in a region")))
}

fn read_up_to(file: &mut File, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut have = 0;
    while have < buf.len() {
        let n = file.read(&mut buf[have..])?;
        if n == 0 {
            break;
        }
        have += n;
    }
    Ok(have)
}

/// `r.<x>.<z>.mca` to `(x, z)`.
fn parse_name(path: &Path) -> Result<(i32, i32), AnvilError> {
    let bad = || AnvilError::Invalid(format!("{} is not named r.<x>.<z>.mca", path.display()));
    let name = path.file_name().and_then(|n| n.to_str()).ok_or_else(bad)?;
    let rest = name
        .strip_prefix("r.")
        .and_then(|n| n.strip_suffix(".mca"))
        .ok_or_else(bad)?;
    let (x, z) = rest.split_once('.').ok_or_else(bad)?;
    Ok((x.parse().map_err(|_| bad())?, z.parse().map_err(|_| bad())?))
}

#[cfg(test)]
mod tests;
