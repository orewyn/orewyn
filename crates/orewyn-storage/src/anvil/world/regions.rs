//! The region files of one dimension.

use std::collections::BTreeMap;
use std::path::PathBuf;

use orewyn_protocol::NbtCompound;

use crate::anvil::compression::Compression;
use crate::anvil::error::AnvilError;
use crate::anvil::region::{ChunkData, REGION_CHUNKS, RegionFile};

/// The most region files of one dimension that stay open. A file holds a descriptor and its
/// 8 KiB header; every write is synced when it is made, so closing one loses nothing. A view
/// distance of 32 touches at most nine regions for each place where players are.
pub const OPEN_FILES: usize = 64;

/// The region files of one dimension, opened when first used. At most [`OPEN_FILES`] stay open:
/// the one that was used longest ago closes for the next.
#[derive(Debug)]
pub struct Regions {
    dir: PathBuf,
    create: bool,
    read_only: bool,
    /// Each open file with the count of [`Self::uses`] when it was last used.
    files: BTreeMap<(i32, i32), (u64, RegionFile)>,
    uses: u64,
}

impl Regions {
    pub(super) fn new(dir: PathBuf, create: bool) -> Self {
        Self {
            dir,
            create,
            read_only: false,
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
        self.dir.join(format!("r.{}.{}.mca", key.0, key.1))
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
            Some(file) if file.has_chunk(x, z) => file.delete_chunk(x, z),
            _ => Ok(()),
        }
    }

    /// Every stored chunk of every region file in the folder, sorted by region then position.
    ///
    /// # Errors
    ///
    /// Fails if the folder or a region file cannot be read.
    pub fn chunks(&mut self) -> Result<Vec<(i32, i32)>, AnvilError> {
        let mut keys = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                if let Some(key) = region_key(&name.to_string_lossy()) {
                    keys.push(key);
                }
            }
        }
        keys.sort_unstable();
        let mut out = Vec::new();
        for key in keys {
            if let Some(file) = self.file(key, false)? {
                for (x, z) in file.chunks() {
                    out.push((key.0 * REGION_CHUNKS + x, key.1 * REGION_CHUNKS + z));
                }
            }
        }
        Ok(out)
    }

    /// The region file, opened on first use; `for_write` creates a missing one in a writable dimension.
    fn file(
        &mut self,
        key: (i32, i32),
        for_write: bool,
    ) -> Result<Option<&mut RegionFile>, AnvilError> {
        if !self.files.contains_key(&key) {
            let path = self.path(key);
            let file = if self.create && for_write {
                RegionFile::open_or_create(&path)?
            } else if !path.exists() {
                return Ok(None);
            } else if self.read_only {
                RegionFile::open_read_only(&path)?
            } else {
                RegionFile::open(&path)?
            };
            if self.files.len() >= OPEN_FILES {
                let oldest = self.files.iter().min_by_key(|(_, (used, _))| *used);
                if let Some(oldest) = oldest.map(|(key, _)| *key) {
                    self.files.remove(&oldest);
                }
            }
            self.files.insert(key, (0, file));
        }
        self.uses += 1;
        Ok(self.files.get_mut(&key).map(|(used, file)| {
            *used = self.uses;
            file
        }))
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

fn region_key(name: &str) -> Option<(i32, i32)> {
    let rest = name.strip_prefix("r.")?.strip_suffix(".mca")?;
    let (x, z) = rest.split_once('.')?;
    Some((x.parse().ok()?, z.parse().ok()?))
}
