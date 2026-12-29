//! The region files of one dimension.
//!
//! Threads share them. Each open file has a lock of its own, which is held for the reads and
//! writes of the file and never to compress, decompress or parse a chunk
//! ([ADR-2849](../../../../docs/adr/ADR-2849-anvil-locks-each-region-file.md)).

pub(crate) mod open;
mod read;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::compression::Compression;
use crate::container::RegionFormat;
use crate::error::AnvilError;
use crate::region::RegionFile;
use crate::region::{ChunkData, REGION_CHUNKS};
use open::{OpenFiles, lock};
use orewyn_storage::region::REGION_EXTENSIONS;

/// The most region files of one dimension that stay open. A file holds a descriptor and its
/// 8 KiB header; every write is synced when it is made, so closing one loses nothing. A view
/// distance of 32 touches at most nine regions for each place where players are.
pub const OPEN_FILES: usize = 64;

/// The most chunk data that the open region files of one dimension keep in memory. Anvil
/// keeps none; a Linear region keeps its compressed chunks. The file in use stays open.
pub const HELD_BYTES: usize = 256 << 20;

/// The region files of one dimension, opened when first used. At most [`OPEN_FILES`] stay open:
/// the one that was used longest ago closes for the next. A file that a thread is using stays.
#[derive(Debug)]
pub struct Regions {
    dir: PathBuf,
    create: bool,
    read_only: bool,
    format: RegionFormat,
    compression: Compression,
    files: Mutex<OpenFiles>,
}

impl Regions {
    pub(super) fn new(dir: PathBuf, create: bool) -> Self {
        Self {
            dir,
            create,
            read_only: false,
            format: RegionFile::FORMAT,
            compression: Compression::Zlib,
            files: Mutex::default(),
        }
    }

    /// The same folder with no write access: nothing is created or written.
    pub(super) fn read_only(dir: PathBuf) -> Self {
        Self {
            read_only: true,
            ..Self::new(dir, false)
        }
    }

    /// The same folder with region files of another format.
    #[must_use]
    pub fn with_format(mut self, format: RegionFormat) -> Self {
        self.format = format;
        self
    }

    /// The same folder, whose writers compress chunks with `compression`.
    #[must_use]
    pub const fn with_compression(mut self, compression: Compression) -> Self {
        self.compression = compression;
        self
    }

    /// What the writers of this folder compress chunks with. Every chunk says how it is
    /// stored, so chunks written another way stay readable.
    #[must_use]
    pub const fn compression(&self) -> Compression {
        self.compression
    }

    /// Fails if the folder holds region files of another format: reading past them
    /// would generate the world again over what they hold.
    pub(crate) fn refuse_other_format(&self) -> Result<(), AnvilError> {
        let own = self.format.extension;
        for other in REGION_EXTENSIONS.into_iter().filter(|e| *e != own) {
            if !self.keys(other).is_empty() {
                return Err(AnvilError::Invalid(format!(
                    "{} holds .{other} region files: use the storage of that format, \
                     or convert the world with `orewyn convert`",
                    self.dir.display(),
                )));
            }
        }
        Ok(())
    }

    /// How many region files are open now.
    #[must_use]
    // test surface: tests see that the open files stay bounded.
    pub fn open_files(&self) -> usize {
        lock(&self.files).len()
    }

    fn path(&self, key: (i32, i32)) -> PathBuf {
        self.dir.join(self.format.file_name(key))
    }

    /// Writes a chunk: `nbt` is uncompressed named-root NBT.
    ///
    /// # Errors
    ///
    /// Fails if the region file cannot be created or written.
    pub fn write_chunk(
        &self,
        cx: i32,
        cz: i32,
        nbt: &[u8],
        compression: Compression,
        timestamp: u32,
    ) -> Result<(), AnvilError> {
        self.write_chunks(&[(cx, cz, nbt)], compression, timestamp)
    }

    /// Writes chunks, with two syncs for each region file that they are in (see
    /// [`RegionFile::write_chunks`]).
    ///
    /// # Errors
    ///
    /// Fails if a region file cannot be created or written.
    pub fn write_chunks(
        &self,
        chunks: &[ChunkData<'_>],
        compression: Compression,
        timestamp: u32,
    ) -> Result<(), AnvilError> {
        let mut packed = Vec::new();
        let ends: Vec<usize> = chunks
            .iter()
            .map(|(_, _, nbt)| {
                self.pack(nbt, compression, &mut packed);
                packed.len()
            })
            .collect();
        let starts = std::iter::once(0).chain(ends.iter().copied());
        let chunks: Vec<ChunkData<'_>> = chunks
            .iter()
            .zip(starts.zip(&ends))
            .map(|(&(x, z, _), (start, &end))| (x, z, packed.get(start..end).unwrap_or_default()))
            .collect();
        self.write_packed(&chunks, compression, timestamp)
    }

    /// Appends a chunk's NBT to `out` as [`Self::write_packed`] takes it, with no hold on a
    /// file.
    pub(crate) fn pack(&self, nbt: &[u8], compression: Compression, out: &mut Vec<u8>) {
        if self.format.takes_packed {
            compression.compress_into(nbt, out);
        } else {
            out.extend_from_slice(nbt);
        }
    }

    /// [`Self::write_chunks`] for chunks that [`Self::pack`] made.
    pub(crate) fn write_packed(
        &self,
        chunks: &[ChunkData<'_>],
        compression: Compression,
        timestamp: u32,
    ) -> Result<(), AnvilError> {
        let mut regions: BTreeMap<(i32, i32), Vec<ChunkData<'_>>> = BTreeMap::new();
        for &(cx, cz, data) in chunks {
            let (key, x, z) = split(cx, cz);
            regions.entry(key).or_default().push((x, z, data));
        }
        if self.read_only {
            return Err(AnvilError::Invalid(
                "no chunk can be written: the world is read-only".into(),
            ));
        }
        if self.create && !self.dir.exists() {
            std::fs::create_dir_all(&self.dir).map_err(|e| AnvilError::io(&self.dir, e))?;
        }
        for (key, chunks) in regions {
            let Some(file) = self.file(key, true)? else {
                return Err(AnvilError::Invalid(format!(
                    "no region file {key:?} and the dimension is read-only"
                )));
            };
            lock(&file).write_packed(&chunks, compression, timestamp)?;
        }
        Ok(())
    }

    /// Removes a chunk, if stored.
    ///
    /// # Errors
    ///
    /// Fails if the region file cannot be read or written.
    pub fn delete_chunk(&self, cx: i32, cz: i32) -> Result<(), AnvilError> {
        let (key, x, z) = split(cx, cz);
        match self.file(key, false)? {
            Some(file) => lock(&file).delete_chunk(x, z),
            None => Ok(()),
        }
    }

    /// The positions of the region files in the folder.
    pub(crate) fn stored(&self) -> Vec<(i32, i32)> {
        self.keys(self.format.extension)
    }

    /// Whether the folder has no region file.
    pub(crate) fn is_empty(&self) -> bool {
        self.keys(self.format.extension).is_empty()
    }

    /// Every stored chunk of every region file in the folder, sorted by region then position.
    ///
    /// # Errors
    ///
    /// Fails if the folder or a region file cannot be read.
    pub fn chunks(&self) -> Result<Vec<(i32, i32)>, AnvilError> {
        let mut out = Vec::new();
        for key in self.keys(self.format.extension) {
            if let Some(file) = self.file(key, false)? {
                let stored = lock(&file).chunks()?;
                for (x, z) in stored {
                    out.push((key.0 * REGION_CHUNKS + x, key.1 * REGION_CHUNKS + z));
                }
            }
        }
        Ok(out)
    }
}

/// The region of a chunk and its position inside it.
const fn split(cx: i32, cz: i32) -> ((i32, i32), i32, i32) {
    (
        (cx.div_euclid(REGION_CHUNKS), cz.div_euclid(REGION_CHUNKS)),
        cx.rem_euclid(REGION_CHUNKS),
        cz.rem_euclid(REGION_CHUNKS),
    )
}
