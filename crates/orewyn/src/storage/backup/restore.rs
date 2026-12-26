//! Putting a backup back. What is in the way is renamed, never removed.

use crate::storage::file::{MAX_JSON, private_options, read_text_within};
use std::io;
use std::path::{Path, PathBuf};

use super::{MANIFEST, Manifest, copy, free, list};

/// What [`restore`] did with one world path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restored {
    /// The path that holds the backup now.
    pub path: PathBuf,
    /// Where what was there before is now.
    pub previous: Option<PathBuf>,
}

/// Puts the copies of a backup back. `target` gives the path of a world by its ID. What is at
/// a path now is renamed, never removed. No instance may have the worlds open.
///
/// # Errors
///
/// No such backup, none of its worlds has a path, or a file cannot be moved or copied.
pub fn restore(
    folder: &Path,
    name: &str,
    target: impl Fn(&str) -> Option<PathBuf>,
) -> io::Result<Vec<Restored>> {
    if !list(folder)?.iter().any(|n| n == name) {
        return Err(io::Error::other(format!("there is no backup `{name}`")));
    }
    let backup = folder.join(name);
    let text = read_text_within(&backup.join(MANIFEST), MAX_JSON)?;
    let manifest: Manifest = toml::from_str(&text).map_err(io::Error::other)?;
    let mut done = Vec::new();
    for (index, copied) in manifest.copy.iter().enumerate() {
        let Some(path) = copied.worlds.iter().find_map(|id| target(id)) else {
            continue;
        };
        // Never a path from the file: the copy is named by its place in the list.
        let from = backup.join(index.to_string());
        // A `path` that is a link stays one: what it points at is replaced.
        let path = path.canonicalize().unwrap_or(path);
        let previous = set_aside(&path, name)?;
        if copied.database {
            set_log_aside(&path, previous.as_deref())?;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let put = if copied.database {
            database(&from, &path)
        } else {
            copy::tree(&from, &path)
        };
        put.map_err(|e| {
            let was = previous.as_ref().map_or_else(String::new, |p| {
                format!("; what was there is in {}", p.display())
            });
            io::Error::other(format!("{}: {e}{was}", path.display()))
        })?;
        done.push(Restored { path, previous });
    }
    if done.is_empty() {
        return Err(io::Error::other(format!(
            "no world of `{name}` has a `path` in the config"
        )));
    }
    Ok(done)
}

/// Copies the content of a database, not its mode: a backup of an earlier version can be
/// readable by other users.
fn database(from: &Path, to: &Path) -> io::Result<()> {
    let mut from = std::fs::File::open(from)?;
    // Not `create_new`: `to` may be a link to a file that is gone.
    let mut to = private_options().create(true).truncate(true).open(to)?;
    io::copy(&mut from, &mut to).map(drop)
}

fn set_aside(path: &Path, backup: &str) -> io::Result<Option<PathBuf>> {
    if !path.exists() {
        return Ok(None);
    }
    let file = path.file_name().ok_or_else(|| {
        io::Error::other(format!("{} has no name to keep it under", path.display()))
    })?;
    let parent = path.parent().unwrap_or_else(|| Path::new(""));
    let kept = format!("{}.before-restore-{backup}", file.to_string_lossy());
    let (_, aside) = free(parent, &kept);
    std::fs::rename(path, &aside)?;
    Ok(Some(aside))
}

/// Moves the write-ahead log of the database at `path` beside the database that was set aside:
/// `SQLite` would replay it into the restored file.
fn set_log_aside(path: &Path, previous: Option<&Path>) -> io::Result<()> {
    let beside = |file: &Path, end: &str| {
        let mut name = file.as_os_str().to_owned();
        name.push(end);
        PathBuf::from(name)
    };
    for end in ["-wal", "-shm"] {
        let log = beside(path, end);
        if log.exists() {
            match previous {
                Some(previous) => std::fs::rename(&log, beside(previous, end))?,
                None => std::fs::remove_file(&log)?,
            }
        }
    }
    Ok(())
}
