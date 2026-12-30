//! The extracted vanilla data of the instance (`host:vanilla-data/files`): tags, noise
//! settings, structure templates, loot tables and reports. Needs the permission
//! `host:vanilla-data/read` and a world-aware plugin world.
//!
//! A path is relative to `data/vanilla/<version>`, with `/` between names. The functions
//! need no [`Ctx`](crate::Ctx), so a world generator and a job call them too. Each copy of a
//! generator has its own memory: keep what you need of a file, not the whole of it.
//!
//! ```
//! use orewyn::prelude::*;
//! use orewyn::vanilla_data;
//!
//! fn stone_drops() -> Result<Vec<u8>, Error> {
//!     vanilla_data::read("data/minecraft/loot_table/blocks/stone.json")
//! }
//! # let _ = stone_drops;
//! ```

use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[cfg(feature = "report")]
use crate::chunks::BlockRegistry;
use crate::error::Error;
use crate::world::host::vanilla_data::files;

/// The names in `folder`, sorted. The name of a folder ends with `/`. The empty string is the
/// folder of the data itself.
///
/// # Errors
///
/// When there is no such folder or the instance has no current vanilla data.
pub fn list(folder: &str) -> Result<Vec<String>, Error> {
    let names = files::list(folder).map_err(Error::new)?;
    Ok(names.lines().map(ToString::to_string).collect())
}

/// The bytes in the file `path`.
///
/// # Errors
///
/// When there is no such file or the instance has no current vanilla data.
pub fn size(path: &str) -> Result<u64, Error> {
    files::size(path).map_err(Error::new)
}

/// The bytes of the file `path` from `offset`, at most 1 MiB of them. It gives no bytes at
/// and after the end.
///
/// # Errors
///
/// As [`size`].
pub fn read_at(path: &str, offset: u64) -> Result<Vec<u8>, Error> {
    files::read(path, offset).map_err(Error::new)
}

/// The whole file `path`, read in parts. A large file needs as much memory of the plugin.
///
/// # Errors
///
/// As [`size`].
pub fn read(path: &str) -> Result<Vec<u8>, Error> {
    let mut whole = Vec::new();
    loop {
        let part = read_at(path, whole.len() as u64)?;
        if part.is_empty() {
            return Ok(whole);
        }
        whole.extend_from_slice(&part);
    }
}

/// The block states of the vanilla data, as `BlockRegistry::from_report` makes them from
/// `reports/blocks.json`, but without reading and parsing that file. It has no block entities.
/// Needs the feature `report`.
///
/// # Errors
///
/// When the instance has no current vanilla data.
#[cfg(feature = "report")]
pub fn block_registry() -> Result<BlockRegistry, Error> {
    let packed = files::blocks().map_err(Error::new)?;
    BlockRegistry::from_packed(&packed).map_err(|e| Error::new(e.to_string()))
}
