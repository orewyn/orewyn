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

/// One copy that a backup holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// Its place in the manifest.
    index: usize,
    /// The IDs of the worlds, or what else it is of, as [`super::BackupSource::worlds`].
    pub worlds: Vec<String>,
    /// A `SQLite` database.
    pub database: bool,
}

/// What the backup `name` holds.
///
/// # Errors
///
/// No such backup, or its manifest cannot be read.
pub fn contents(folder: &Path, name: &str) -> io::Result<Vec<Held>> {
    if !list(folder)?.iter().any(|n| n == name) {
        return Err(io::Error::other(format!("there is no backup `{name}`")));
    }
    let text = read_text_within(&folder.join(name).join(MANIFEST), MAX_JSON)?;
    let manifest: Manifest = toml::from_str(&text).map_err(io::Error::other)?;
    let held = manifest.copy.into_iter().enumerate();
    Ok(held
        .map(|(index, copied)| Held {
            index,
            worlds: copied.worlds,
            database: copied.database,
        })
        .collect())
}

/// Puts every copy of a backup back. `target` gives the path of a world by its ID. What is at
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
    let places = contents(folder, name)?.into_iter().filter_map(|held| {
        let path = held.worlds.iter().find_map(|id| target(id))?;
        Some((held, path))
    });
    let done = put_back(folder, name, places)?;
    if done.is_empty() {
        return Err(io::Error::other(format!(
            "no world of `{name}` has a `path` in the config"
        )));
    }
    Ok(done)
}

/// Puts each copy of the backup `name` at the path that it is paired with, as [`restore`].
///
/// # Errors
///
/// A file cannot be moved or copied.
pub fn put_back(
    folder: &Path,
    name: &str,
    places: impl IntoIterator<Item = (Held, PathBuf)>,
) -> io::Result<Vec<Restored>> {
    let backup = folder.join(name);
    let mut done = Vec::new();
    for (held, path) in places {
        // Never a path from the file: the copy is named by its place in the list.
        let from = backup.join(held.index.to_string());
        // A `path` that is a link stays one: what it points at is replaced.
        let path = path.canonicalize().unwrap_or(path);
        let previous = set_aside(&path, name)?;
        if held.database {
            set_log_aside(&path, previous.as_deref())?;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let put = if held.database {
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
