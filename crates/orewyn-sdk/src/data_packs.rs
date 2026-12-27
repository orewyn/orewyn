//! The files of the data packs of the default world (`host:data-packs/files`). They are of
//! every kind: functions, predicates, item modifiers, dialogs and what the instance does
//! not read itself. Needs the permission `host:data-packs/read` and a world-aware plugin
//! world.
//!
//! A path starts with `data/`. The functions need no [`Ctx`](crate::Ctx), so a world
//! generator and a job call them too. To run a function, run the command with
//! [`Ctx::run_command`](crate::Ctx).
//!
//! ```
//! use orewyn::data_packs;
//! use orewyn::prelude::*;
//!
//! fn dialog() -> Result<Option<Vec<u8>>, Error> {
//!     data_packs::read("data/acme/dialog/welcome.json")
//! }
//! # let _ = dialog;
//! ```

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::error::Error;
use crate::world::host::data_packs::files;

/// The names in `folder`, sorted. The name of a folder ends with `/`. The empty string is
/// the top. A folder that no pack has is empty.
///
/// # Errors
///
/// When the permission is missing.
pub fn list(folder: &str) -> Result<Vec<String>, Error> {
    let names = files::list(folder).map_err(Error::new)?;
    Ok(names.lines().map(ToString::to_string).collect())
}

/// The file `path` of the pack that wins, or `None` if no pack gives it.
///
/// # Errors
///
/// When the file cannot be read or is over 16 MiB.
pub fn read(path: &str) -> Result<Option<Vec<u8>>, Error> {
    let top = count(path)?.checked_sub(1);
    top.map(|copy| read_copy(path, copy)).transpose()
}

/// How many packs give the file `path`.
///
/// # Errors
///
/// When the permission is missing.
pub fn count(path: &str) -> Result<u32, Error> {
    files::count(path).map_err(Error::new)
}

/// The file `path` of one pack. `copy` counts the packs that give it from the lowest, so
/// files that add up, such as tags, are read from 0 to `count - 1`.
///
/// # Errors
///
/// As [`read`], and when there is no such copy.
pub fn read_copy(path: &str, copy: u32) -> Result<Vec<u8>, Error> {
    let mut whole = Vec::new();
    loop {
        let part = files::read(path, copy, whole.len() as u64).map_err(Error::new)?;
        if part.is_empty() {
            return Ok(whole);
        }
        whole.extend_from_slice(&part);
    }
}
