//! Backups on disk. A backup is a folder that holds a copy of each world path and a manifest
//! that says which worlds each copy is of. It is written under a `.partial` name and renamed
//! when it is whole, so a folder with a manifest and no such name is complete.

mod copy;
mod restore;

pub use restore::{Restored, restore};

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

/// Keeps every file of the sources that is not chunk storage as it is now, for the next
/// [`create`]: the other files are replaced by a rename and never written in place, so a hard
/// link holds their content. Call it where nothing writes, and keep chunk files unwritten
/// until [`create`] is done.
///
/// # Errors
///
/// A folder cannot be read or written; nothing stays pinned.
// ponytail: one link for each file while the tick stands, so it grows with the players ever
// seen. Upgrade path: keep the old file when a writer first replaces it during the copy.
pub fn pin(sources: &[BackupSource]) -> io::Result<()> {
    let pinned = sources.iter().filter(|s| !s.database && s.path.is_dir());
    let done = pinned.into_iter().try_for_each(|source| {
        // The `path` may be a link to another disk.
        let from = source.path.canonicalize()?;
        let into = from.join(copy::PINNED);
        // A crash may have left one behind.
        if into.exists() {
            std::fs::remove_dir_all(&into)?;
        }
        copy::each(&from, &into, &|from, to| {
            if copy::holds_chunks(from) {
                return Ok(());
            }
            // Not every file system has hard links.
            std::fs::hard_link(from, to).or_else(|_| std::fs::copy(from, to).map(drop))
        })
    });
    if done.is_err() {
        unpin(sources);
    }
    done
}

fn unpin(sources: &[BackupSource]) {
    for source in sources.iter().filter(|s| !s.database) {
        let pinned = source.path.join(copy::PINNED);
        if pinned.exists()
            && let Err(e) = std::fs::remove_dir_all(&pinned)
        {
            tracing::warn!(
                file.path = %pinned.display(),
                exception.message = %e,
                "a pinned file of a backup was not removed"
            );
        }
    }
}

/// Copies every source into a new backup of `folder` and returns its name, a database with
/// `snapshot`. A source that is not there yet is left out. Where [`pin`] ran, only chunk files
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
    let made = make(folder, sources, snapshot);
    unpin(sources);
    made
}

fn make(folder: &Path, sources: &[BackupSource], snapshot: Snapshot<'_>) -> io::Result<String> {
    std::fs::create_dir_all(folder)?;
    let (name, done) = free(folder, &stamp(OffsetDateTime::now_utc()));
    let partial = folder.join(format!("{name}{PARTIAL}"));
    let made = write(&partial, sources, snapshot).and_then(|()| std::fs::rename(&partial, &done));
    if made.is_err() {
        // The error of the copy says more than one of the cleanup.
        let _ = std::fs::remove_dir_all(&partial);
    }
    made.map(|()| name)
}

fn write(into: &Path, sources: &[BackupSource], snapshot: Snapshot<'_>) -> io::Result<()> {
    std::fs::create_dir(into)?;
    let mut manifest = Manifest { copy: Vec::new() };
    for source in sources.iter().filter(|s| s.path.exists()) {
        // Numbered by the place in the manifest, which is how a restore finds it.
        let name = manifest.copy.len().to_string();
        // The `path` may be a link to another disk.
        let from = source.path.canonicalize()?;
        if source.database {
            snapshot(&from, &into.join(&name))?;
        } else if from.join(copy::PINNED).is_dir() {
            let to = into.join(&name);
            copy::each(&from, &to, &|from, to| {
                if copy::holds_chunks(from) {
                    std::fs::copy(from, to)?;
                }
                Ok(())
            })?;
            copy::tree(&from.join(copy::PINNED), &to)?;
        } else {
            copy::tree(&from, &into.join(&name))?;
        }
        manifest.copy.push(Copied {
            name,
            worlds: source.worlds.clone(),
            database: source.database,
        });
    }
    let text = toml::to_string(&manifest).map_err(io::Error::other)?;
    std::fs::write(into.join(MANIFEST), text)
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
