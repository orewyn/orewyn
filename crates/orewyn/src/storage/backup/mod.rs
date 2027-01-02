//! Backups on disk. A backup is a folder that holds a copy of each world path and a manifest
//! that says which worlds each copy is of. It is written under a `.partial` name and renamed
//! when it is whole, so a folder with a manifest and no such name is complete. A file that the
//! backup before holds too is linked to it, so each looks whole and takes its space once.

mod copy;
mod pin;
mod restore;
mod share;

pub use pin::pin;
use pin::unpin;
pub use restore::{Held, Restored, contents, put_back, restore};

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// The file that names what a backup holds.
const MANIFEST: &str = "orewyn-backup.toml";
/// The end of the name of a backup that is being written.
const PARTIAL: &str = ".partial";

/// A path that a backup copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupSource {
    /// The IDs of the worlds, or what else is stored there: how a restore finds its place.
    pub worlds: Vec<String>,
    /// The folder or file.
    pub path: PathBuf,
    /// A `SQLite` database: it is not copied as a file, and its write-ahead log goes with it.
    pub database: bool,
}

/// Copies a database that is in use into a new file.
pub type Snapshot<'a> = &'a dyn Fn(&Path, &Path) -> io::Result<()>;

#[derive(Debug, Serialize, Deserialize)]
struct Manifest {
    copy: Vec<Copied>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Copied {
    /// The name of the copy inside the backup.
    name: String,
    worlds: Vec<String>,
    #[serde(default)]
    database: bool,
}

/// The name of a backup made at `now`: `2026-12-25_03-00-00`, in UTC, so names sort by age.
fn stamp(now: OffsetDateTime) -> String {
    format!(
        "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    )
}

/// A path under `base` that nothing has yet: `name`, or `name-2` and so on.
fn free(base: &Path, name: &str) -> (String, PathBuf) {
    let mut at = 1_u32;
    let mut full = name.to_owned();
    loop {
        let path = base.join(&full);
        if !path.exists() && !base.join(format!("{full}{PARTIAL}")).exists() {
            return (full, path);
        }
        at += 1;
        full = format!("{name}-{at}");
    }
}

/// Copies every source into a new backup of `folder` and returns its name, a database with
/// `snapshot`. A file that is the same as in the backup before is a hard link to that one,
/// where the disk takes links. A source that is not there yet is left out. Where [`pin`] ran, only chunk files
/// are read from the source itself, and what was pinned is removed afterwards.
///
/// # Errors
///
/// A file cannot be read or written; the unfinished backup is removed.
pub fn create(
    folder: &Path,
    sources: &[BackupSource],
    snapshot: Snapshot<'_>,
) -> io::Result<String> {
    create_when(folder, sources, snapshot, || Ok(()))
}

/// [`create`] that copies the databases at once, and the folders and files after `ready`
/// returns: until then a writer may still write their chunks.
///
/// # Errors
///
/// As [`create`], and what `ready` returns.
pub fn create_when(
    folder: &Path,
    sources: &[BackupSource],
    snapshot: Snapshot<'_>,
    ready: impl FnOnce() -> io::Result<()>,
) -> io::Result<String> {
    let made = make(folder, sources, snapshot, ready);
    unpin(sources);
    made
}

fn make(
    folder: &Path,
    sources: &[BackupSource],
    snapshot: Snapshot<'_>,
    ready: impl FnOnce() -> io::Result<()>,
) -> io::Result<String> {
    std::fs::create_dir_all(folder)?;
    let (name, done) = free(folder, &stamp(OffsetDateTime::now_utc()));
    let partial = folder.join(format!("{name}{PARTIAL}"));
    let before = share::Before::of(folder);
    let made = write(&partial, sources, &before, snapshot, ready)
        .and_then(|()| std::fs::rename(&partial, &done));
    if made.is_err() {
        // The error of the copy says more than one of the cleanup.
        let _ = std::fs::remove_dir_all(&partial);
    }
    made.map(|()| name)
}

fn write(
    into: &Path,
    sources: &[BackupSource],
    before: &share::Before,
    snapshot: Snapshot<'_>,
    ready: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    std::fs::create_dir(into)?;
    let mut manifest = Manifest { copy: Vec::new() };
    for source in sources.iter().filter(|s| s.database) {
        copy_source(into, source, before, snapshot, &mut manifest)?;
    }
    ready()?;
    for source in sources.iter().filter(|s| !s.database) {
        copy_source(into, source, before, snapshot, &mut manifest)?;
    }
    let text = toml::to_string(&manifest).map_err(io::Error::other)?;
    std::fs::write(into.join(MANIFEST), text)
}

/// Copies one source, if it is there, and names it in the manifest.
fn copy_source(
    into: &Path,
    source: &BackupSource,
    before: &share::Before,
    snapshot: Snapshot<'_>,
    manifest: &mut Manifest,
) -> io::Result<()> {
    if !source.path.exists() {
        return Ok(());
    }
    // Numbered by the place in the manifest, which is how a restore finds it.
    let name = manifest.copy.len().to_string();
    // The `path` may be a link to another disk.
    let from = source.path.canonicalize()?;
    let to = into.join(&name);
    let before = before.copy_of(source);
    if source.database {
        snapshot(&from, &to)?;
        if let Some(before) = &before {
            share::database(&to, before)?;
        }
    } else {
        copy::world(&from, &to, before.as_deref())?;
    }
    manifest.copy.push(Copied {
        name,
        worlds: source.worlds.clone(),
        database: source.database,
    });
    Ok(())
}

/// The complete backups of `folder`, the oldest first.
///
/// # Errors
///
/// The folder cannot be read. One that does not exist holds nothing.
pub fn list(folder: &Path) -> io::Result<Vec<String>> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry?;
        if let Ok(name) = entry.file_name().into_string()
            && !name.ends_with(PARTIAL)
            && entry.path().join(MANIFEST).is_file()
        {
            names.push(name);
        }
    }
    // `-10` of the same second sorts after `-9`.
    names.sort_by_key(|n| (n.get(..19).map(str::to_owned), n.len(), n.clone()));
    Ok(names)
}

/// Removes the oldest complete backups until `keep` are left. Nothing else in the folder is
/// touched.
///
/// # Errors
///
/// The folder cannot be read, or a backup cannot be removed.
pub fn prune(folder: &Path, keep: usize) -> io::Result<()> {
    let names = list(folder)?;
    let old = names.len().saturating_sub(keep);
    for name in names.iter().take(old) {
        std::fs::remove_dir_all(folder.join(name))?;
    }
    Ok(())
}

#[cfg(test)]
mod property_tests;
#[cfg(test)]
mod tests;
