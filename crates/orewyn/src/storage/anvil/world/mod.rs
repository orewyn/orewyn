//! The folder of a world, as the vanilla server lays it out.
//!
//! Read from what the vanilla server of 26.4.1 writes: `level.dat` and
//! `session.lock` at the top, `data/` for world-wide state, and for each
//! dimension `dimensions/<namespace>/<path>/region/r.<x>.<z>.mca`.

mod regions;

use crate::storage::file::{MAX_DAT, read_within};
use std::path::{Path, PathBuf};

use crate::wire::NbtCompound;
use flate2::read::GzDecoder;
use std::io::Read;

use crate::storage::anvil::compression::MAX_DECOMPRESSED;
use crate::storage::anvil::error::AnvilError;
pub use regions::Regions;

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
        Ok(Regions::new(self.dimension_dir(id)?.join("region"), create))
    }

    /// Opens the chunks of a dimension with no write access.
    ///
    /// # Errors
    ///
    /// Fails if `id` is not a dimension ID.
    pub fn dimension_read_only(&self, id: &str) -> Result<Regions, AnvilError> {
        Ok(Regions::read_only(self.dimension_dir(id)?.join("region")))
    }

    /// Like [`WorldFolder::part`], with no write access.
    pub(crate) fn part_read_only(&self, id: &str, part: &str) -> Result<Regions, AnvilError> {
        Ok(Regions::read_only(self.dimension_dir(id)?.join(part)))
    }

    /// The region files of another kind of a dimension, such as `entities`.
    pub(crate) fn part(&self, id: &str, part: &str) -> Result<Regions, AnvilError> {
        Ok(Regions::new(self.dimension_dir(id)?.join(part), true))
    }

    /// The entity files of a dimension (`entities/`), like [`Self::dimension`].
    ///
    /// # Errors
    ///
    /// Fails if `id` is not a dimension ID.
    pub fn entities(&self, id: &str, create: bool) -> Result<Regions, AnvilError> {
        Ok(Regions::new(
            self.dimension_dir(id)?.join("entities"),
            create,
        ))
    }

    /// The point of interest files of a dimension (`poi/`), like [`Self::dimension`].
    ///
    /// # Errors
    ///
    /// Fails if `id` is not a dimension ID.
    pub fn poi(&self, id: &str, create: bool) -> Result<Regions, AnvilError> {
        Ok(Regions::new(self.dimension_dir(id)?.join("poi"), create))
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
    let bytes = read_within(path, MAX_DAT).map_err(|e| AnvilError::io(path, e))?;
    decode_gzip_nbt(&bytes, path)
}

/// The NBT of the gzip-compressed `bytes`; `path` names them in an error.
pub(crate) fn decode_gzip_nbt(bytes: &[u8], path: &Path) -> Result<NbtCompound, AnvilError> {
    decode_gzip_nbt_within(bytes, path, MAX_DECOMPRESSED)
}

/// As [`decode_gzip_nbt`], of a file that decompresses to at most `max` bytes.
pub(crate) fn decode_gzip_nbt_within(
    bytes: &[u8],
    path: &Path,
    max: usize,
) -> Result<NbtCompound, AnvilError> {
    let corrupt = |reason: String| AnvilError::corrupt(path.display().to_string(), reason);
    let mut raw = Vec::new();
    GzDecoder::new(bytes)
        .take(u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1))
        .read_to_end(&mut raw)
        .map_err(|e| corrupt(e.to_string()))?;
    if raw.len() > max {
        return Err(corrupt("decompresses to over the size limit".into()));
    }
    let mut input = raw.as_slice();
    NbtCompound::decode_named(&mut input)
        .map(|(_, c)| c)
        .map_err(|e| AnvilError::Nbt {
            what: path.display().to_string(),
            reason: e.to_string(),
        })
}

#[cfg(test)]
mod tests;
