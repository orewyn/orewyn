//! The data packs of the default world: their files (`host:data-packs/files`), and which of
//! them are on (`host:data-packs/manage`, [`packs`] and
//! [`Ctx::reload_data_packs`](crate::Ctx::reload_data_packs)). The files are of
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

use crate::answer::{Answer, Ticket};
use crate::ctx::Ctx;
use crate::error::Error;
use crate::world::host::data_packs::{files, manage};

/// One pack of the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pack {
    /// Its ID, such as `file/bonus` for `datapacks/bonus`.
    pub id: String,
    /// Whether `level.dat` switches it on.
    pub enabled: bool,
}

/// Every pack of the folder. Those that are on come first, the lowest first. Needs the
/// permission `host:data-packs/manage`.
///
/// # Errors
///
/// When the permission is missing or `level.dat` cannot be read.
pub fn packs() -> Result<Vec<Pack>, Error> {
    let lines = manage::list().map_err(Error::new)?;
    Ok(lines
        .lines()
        .filter_map(|line| line.rsplit_once('\t'))
        .map(|(id, on)| Pack {
            id: id.to_string(),
            enabled: on == "true",
        })
        .collect())
}

impl Ctx {
    /// Reads tags, recipes, loot tables, predicates, item modifiers, advancements and
    /// functions of the data packs again, beside the ticks. The new content holds from the
    /// end of one tick, for players who are online too, and the edits that plugins made stay
    /// on top. With `enabled` it also switches the packs: those named are on, the lowest
    /// first, and every other one is off, which `level.dat` keeps. Needs the permission
    /// `host:data-packs/manage`.
    ///
    /// The answer arrives in a later tick at `#[orewyn::data_packs_reloaded]`. When it is an
    /// error, the old content stays.
    ///
    /// # Errors
    ///
    /// When the permission is missing, a reload is already running, or it is called in a
    /// decide handler.
    ///
    /// ```
    /// use orewyn::data_packs;
    /// use orewyn::prelude::*;
    ///
    /// fn switch_off(ctx: &mut Ctx, id: &str) -> Result<(), Error> {
    ///     let all = data_packs::packs()?;
    ///     let kept = all.iter().filter(|p| p.enabled && p.id != id);
    ///     let enabled: Vec<&str> = kept.map(|p| p.id.as_str()).collect();
    ///     ctx.reload_data_packs(Some(&enabled))?;
    ///     Ok(())
    /// }
    /// # let _ = switch_off;
    /// ```
    pub fn reload_data_packs(&mut self, enabled: Option<&[&str]>) -> Result<Ticket, Error> {
        let enabled: Option<Vec<String>> =
            enabled.map(|ids| ids.iter().map(ToString::to_string).collect());
        let ticket = manage::reload(enabled.as_deref()).map_err(Error::new)?;
        Ok(Ticket(ticket))
    }
}

/// The answer of a reload: empty for success, else why the old content stays.
pub(crate) fn reply(ticket: u64, bytes: &[u8]) -> Answer<()> {
    let result = match bytes {
        [] => Ok(()),
        why => Err(Error::new(String::from_utf8_lossy(why).into_owned())),
    };
    Answer::new(ticket, result)
}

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
