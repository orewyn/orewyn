//! The region files of one dimension.

use std::collections::BTreeMap;
use std::path::PathBuf;

use orewyn_protocol::NbtCompound;

use crate::anvil::compression::Compression;
use crate::anvil::container::{Access, RegionContainer, RegionFormat};
use crate::anvil::error::AnvilError;
use crate::anvil::region::{ChunkData, REGION_CHUNKS};

/// The most region files of one dimension that stay open. A file holds a descriptor and its
/// 8 KiB header; every write is synced when it is made, so closing one loses nothing. A view
/// distance of 32 touches at most nine regions for each place where players are.
pub const OPEN_FILES: usize = 64;

/// The most chunk data that the open region files of one dimension keep in memory. Anvil
/// keeps none; a Linear region keeps its compressed chunks. The file in use stays open.
pub const HELD_BYTES: usize = 256 << 20;

/// The region files of one dimension, opened when first used. At most [`OPEN_FILES`] stay open:
/// the one that was used longest ago closes for the next.
#[derive(Debug)]
pub struct Regions {
    dir: PathBuf,
    create: bool,
    read_only: bool,
    format: RegionFormat,
    /// Each open file with the count of [`Self::uses`] when it was last used.
    files: BTreeMap<(i32, i32), (u64, Box<dyn RegionContainer>)>,
    uses: u64,
}

impl Regions {
    pub(super) fn new(dir: PathBuf, create: bool) -> Self {
        Self {
            dir,
            create,
            read_only: false,
            format: RegionFormat::Anvil,
            files: BTreeMap::new(),
            uses: 0,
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

    /// Fails if the folder holds region files of the other format: reading past them
    /// would generate the world again over what they hold.
    pub(crate) fn refuse_other_format(&self) -> Result<(), AnvilError> {
        let other = self.format.other();
        if self.keys(other).is_empty() {
            return Ok(());
        }
        Err(AnvilError::Invalid(format!(
            "{} holds .{} region files: use the storage of that format, \
             or convert the world with `orewyn convert`",
            self.dir.display(),
            other.extension()
        )))
    }

    /// How many region files are open now.
    #[must_use]
    pub fn open_files(&self) -> usize {
        self.files.len()
    }

    /// The region file that holds, or would hold, a chunk.
    #[must_use]
    pub fn file_path(&self, cx: i32, cz: i32) -> PathBuf {
        let (key, ..) = split(cx, cz);
        self.path(key)
    }

    fn path(&self, key: (i32, i32)) -> PathBuf {
        self.dir.join(self.format.file_name(key))
    }

    /// The chunk's NBT, or `None` if it is not stored.
    ///
    /// # Errors
    ///
    /// Fails if the region file or the chunk is invalid.
    pub fn read_nbt(&mut self, cx: i32, cz: i32) -> Result<Option<NbtCompound>, AnvilError> {
        let (key, x, z) = split(cx, cz);
        match self.file(key, false)? {
            Some(file) => file.read_nbt(x, z),
            None => Ok(None),
        }
    }

    /// Writes a chunk: `nbt` is uncompressed named-root NBT.
    ///
    /// # Errors
    ///
    /// Fails if the region file cannot be created or written.
    pub fn write_chunk(
        &mut self,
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
        &mut self,
        chunks: &[ChunkData<'_>],
        compression: Compression,
        timestamp: u32,
    ) -> Result<(), AnvilError> {
        let mut regions: BTreeMap<(i32, i32), Vec<ChunkData<'_>>> = BTreeMap::new();
        for &(cx, cz, nbt) in chunks {
            let (key, x, z) = split(cx, cz);
            regions.entry(key).or_default().push((x, z, nbt));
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
            match self.file(key, true)? {
                Some(file) => file.write_chunks(&chunks, compression, timestamp)?,
                None => {
                    return Err(AnvilError::Invalid(format!(
                        "no region file {key:?} and the dimension is read-only"
                    )));
                }
            }
        }
        Ok(())
    }

    /// Removes a chunk, if stored.
    ///
    /// # Errors
    ///
    /// Fails if the region file cannot be read or written.
    pub fn delete_chunk(&mut self, cx: i32, cz: i32) -> Result<(), AnvilError> {
        let (key, x, z) = split(cx, cz);
        match self.file(key, false)? {
            Some(file) => file.delete_chunk(x, z),
            None => Ok(()),
        }
    }

    /// Every stored chunk of every region file in the folder, sorted by region then position.
    ///
    /// # Errors
    ///
    /// Fails if the folder or a region file cannot be read.
    pub fn chunks(&mut self) -> Result<Vec<(i32, i32)>, AnvilError> {
        let mut out = Vec::new();
        for key in self.keys(self.format) {
            if let Some(file) = self.file(key, false)? {
                for (x, z) in file.chunks()? {
                    out.push((key.0 * REGION_CHUNKS + x, key.1 * REGION_CHUNKS + z));
                }
            }
        }
        Ok(out)
    }

    /// The regions of the files of `format` in the folder, sorted.
    fn keys(&self, format: RegionFormat) -> Vec<(i32, i32)> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut keys: Vec<_> = entries
            .flatten()
            .filter_map(|e| format.region_key(&e.file_name().to_string_lossy()))
            .collect();
        keys.sort_unstable();
        keys
    }

    /// The region file, opened on first use; `for_write` creates a missing one in a writable dimension.
    fn file(
        &mut self,
        key: (i32, i32),
        for_write: bool,
    ) -> Result<Option<&mut Box<dyn RegionContainer>>, AnvilError> {
        if !self.files.contains_key(&key) {
            let path = self.path(key);
            let access = if self.create && for_write {
                Access::Create
            } else if !path.exists() {
                return Ok(None);
            } else if self.read_only {
                Access::ReadOnly
            } else {
                Access::Write
            };
            let file = self.format.open(&path, access)?;
            self.files.insert(key, (0, file));
        }
        self.uses += 1;
        if let Some((used, _)) = self.files.get_mut(&key) {
            *used = self.uses;
        }
        self.close_oldest();
        Ok(self.files.get_mut(&key).map(|(_, file)| file))
    }

    /// Closes the files that were used longest ago while there are too many, or they hold
    /// too much. The file used last stays.
    fn close_oldest(&mut self) {
        while self.files.len() > 1
            && (self.files.len() > OPEN_FILES || self.held_bytes() > HELD_BYTES)
        {
            let oldest = self.files.iter().min_by_key(|(_, (used, _))| *used);
            let Some(oldest) = oldest.map(|(key, _)| *key) else {
                return;
            };
            self.files.remove(&oldest);
        }
    }

    /// The chunk data that the open region files keep in memory.
    #[must_use]
    pub fn held_bytes(&self) -> usize {
        self.files.values().map(|(_, f)| f.held_bytes()).sum()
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
