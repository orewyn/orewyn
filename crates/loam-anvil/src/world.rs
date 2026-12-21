//! The folder of a world, as the vanilla server lays it out.
//!
//! Read from what the vanilla server of 26.4.1 writes: `level.dat` and
//! `session.lock` at the top, `data/` for world-wide state, and for each
//! dimension `dimensions/<namespace>/<path>/region/r.<x>.<z>.mca`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use loam_protocol::NbtCompound;
use std::io::Read;

use crate::compression::{Compression, MAX_DECOMPRESSED};
use crate::error::AnvilError;
use crate::region::{REGION_CHUNKS, RegionFile};

/// A world folder.
#[derive(Debug, Clone)]
pub struct WorldFolder {
    root: PathBuf,
}

impl WorldFolder {
    /// The world at `root`. Nothing is read or created.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The world folder.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// `level.dat`.
    #[must_use]
    pub fn level_dat(&self) -> PathBuf {
        self.root.join("level.dat")
    }

    /// `session.lock`.
    #[must_use]
    pub fn session_lock(&self) -> PathBuf {
        self.root.join("session.lock")
    }

    /// The folder of a dimension, such as `minecraft:overworld`.
    ///
    /// # Errors
    ///
    /// Fails if `id` is not `namespace:path` of lowercase letters, digits and `_-./`.
    pub fn dimension_dir(&self, id: &str) -> Result<PathBuf, AnvilError> {
        let valid = |s: &str| {
            !s.is_empty()
                && !s.split('/').any(|p| p.is_empty() || p == "." || p == "..")
                && s.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-./".contains(c))
        };
        match id.split_once(':') {
            Some((ns, path)) if valid(ns) && !ns.contains('/') && valid(path) => {
                Ok(self.root.join("dimensions").join(ns).join(path))
            }
            _ => Err(AnvilError::Invalid(format!("{id:?} is not a dimension ID"))),
        }
    }

    /// Opens the chunks of a dimension. With `create`, missing region files are created.
    ///
    /// # Errors
    ///
    /// Fails if `id` is not a dimension ID.
    pub fn dimension(&self, id: &str, create: bool) -> Result<Regions, AnvilError> {
        Ok(Regions {
            dir: self.dimension_dir(id)?.join("region"),
            create,
            files: BTreeMap::new(),
        })
    }

    /// Reads `level.dat`: gzip-compressed NBT.
    ///
    /// # Errors
    ///
    /// Fails if the file is missing or malformed.
    pub fn read_level_dat(&self) -> Result<NbtCompound, AnvilError> {
        read_gzip_nbt(&self.level_dat())
    }
}

/// Reads a gzip-compressed NBT file (`level.dat` and the files in `data/`).
///
/// # Errors
///
/// Fails if the file is missing, not gzip, or malformed NBT.
pub fn read_gzip_nbt(path: &Path) -> Result<NbtCompound, AnvilError> {
    let bytes = std::fs::read(path).map_err(|e| AnvilError::io(path, e))?;
    let mut raw = Vec::new();
    GzDecoder::new(bytes.as_slice())
        .take(u64::try_from(MAX_DECOMPRESSED).unwrap_or(u64::MAX))
        .read_to_end(&mut raw)
        .map_err(|e| AnvilError::corrupt(path.display().to_string(), e.to_string()))?;
    let mut input = raw.as_slice();
    NbtCompound::decode_named(&mut input)
        .map(|(_, c)| c)
        .map_err(|e| AnvilError::Nbt {
            what: path.display().to_string(),
            reason: e.to_string(),
        })
}

/// The region files of one dimension, opened when first used.
#[derive(Debug)]
pub struct Regions {
    dir: PathBuf,
    create: bool,
    files: BTreeMap<(i32, i32), RegionFile>,
}

impl Regions {
    /// The chunk's NBT, or `None` if it is not stored.
    ///
    /// # Errors
    ///
    /// Fails if the region file or the chunk is invalid.
    pub fn read_nbt(&mut self, cx: i32, cz: i32) -> Result<Option<NbtCompound>, AnvilError> {
        let (key, x, z) = split(cx, cz);
        match self.file(key)? {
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
        let (key, x, z) = split(cx, cz);
        let create = self.create;
        if create && !self.dir.exists() {
            std::fs::create_dir_all(&self.dir).map_err(|e| AnvilError::io(&self.dir, e))?;
        }
        match self.file(key)? {
            Some(file) => file.write_chunk(x, z, nbt, compression, timestamp),
            None => Err(AnvilError::Invalid(format!(
                "no region file for chunk ({cx}, {cz}) and the dimension is read-only"
            ))),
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
            if let Some(file) = self.file(key)? {
                for (x, z) in file.chunks() {
                    out.push((key.0 * REGION_CHUNKS + x, key.1 * REGION_CHUNKS + z));
                }
            }
        }
        Ok(out)
    }

    fn file(&mut self, key: (i32, i32)) -> Result<Option<&mut RegionFile>, AnvilError> {
        if !self.files.contains_key(&key) {
            let path = self.dir.join(format!("r.{}.{}.mca", key.0, key.1));
            let file = if self.create {
                RegionFile::open_or_create(&path)?
            } else if path.exists() {
                RegionFile::open(&path)?
            } else {
                return Ok(None);
            };
            self.files.insert(key, file);
        }
        Ok(self.files.get_mut(&key))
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

#[cfg(test)]
mod tests {
    use super::*;
    use loam_protocol::Nbt;

    #[test]
    fn chunks_in_negative_regions_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let world = WorldFolder::new(dir.path());
        let mut regions = world.dimension("minecraft:overworld", true).unwrap();
        let mut nbt = Vec::new();
        NbtCompound::new()
            .with("xPos", Nbt::Int(-33))
            .encode_named("", &mut nbt);
        regions
            .write_chunk(-33, 5, &nbt, Compression::Zlib, 1)
            .unwrap();
        regions
            .write_chunk(40, -1, &nbt, Compression::Lz4, 1)
            .unwrap();
        assert_eq!(regions.chunks().unwrap(), vec![(-33, 5), (40, -1)]);
        let mut again = world.dimension("minecraft:overworld", false).unwrap();
        let c = again.read_nbt(-33, 5).unwrap().unwrap();
        assert_eq!(c.get("xPos"), Some(&Nbt::Int(-33)));
        assert_eq!(again.read_nbt(0, 0).unwrap(), None);
        assert!(
            dir.path()
                .join("dimensions/minecraft/overworld/region/r.-2.0.mca")
                .exists()
        );
    }

    #[test]
    fn dimension_ids_are_checked() {
        let world = WorldFolder::new("/w");
        assert!(world.dimension_dir("minecraft:the_nether").is_ok());
        assert!(world.dimension_dir("pack:deep/sky").is_ok());
        for bad in ["overworld", "a:../b", "a:", ":b", "A:b", "a:b//c", "a/b:c"] {
            assert!(world.dimension_dir(bad).is_err(), "{bad}");
        }
    }
}
