//! Backups on disk. A backup is a folder that holds a copy of each world path and a manifest
//! that says which worlds each copy is of. It is written under a `.partial` name and renamed
//! when it is whole, so a folder with a manifest and no such name is complete.

mod copy;

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// The file that names what a backup holds.
const MANIFEST: &str = "orewyn-backup.toml";
/// The end of the name of a backup that is being written.
const PARTIAL: &str = ".partial";

/// A world path and the worlds that are stored in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupSource {
    /// The world IDs.
    pub worlds: Vec<String>,
    /// The folder or file of the save.
    pub path: PathBuf,
}

#[derive(Debug, Serialize, Deserialize)]
struct Manifest {
    copy: Vec<Copied>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Copied {
    /// The name of the copy inside the backup.
    name: String,
    worlds: Vec<String>,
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

/// Copies every source into a new backup of `folder` and returns its name. A source that is
/// not there yet is left out.
///
/// # Errors
///
/// A file cannot be read or written; the unfinished backup is removed.
pub fn create(folder: &Path, sources: &[BackupSource]) -> io::Result<String> {
    std::fs::create_dir_all(folder)?;
    let (name, done) = free(folder, &stamp(OffsetDateTime::now_utc()));
    let partial = folder.join(format!("{name}{PARTIAL}"));
    let made = write(&partial, sources).and_then(|()| std::fs::rename(&partial, &done));
    if made.is_err() {
        // The error of the copy says more than one of the cleanup.
        let _ = std::fs::remove_dir_all(&partial);
    }
    made.map(|()| name)
}

fn write(into: &Path, sources: &[BackupSource]) -> io::Result<()> {
    std::fs::create_dir(into)?;
    let mut manifest = Manifest { copy: Vec::new() };
    for source in sources.iter().filter(|s| s.path.exists()) {
        // Numbered by the place in the manifest, which is how a restore finds it.
        let name = manifest.copy.len().to_string();
        // The `path` may be a link to another disk.
        copy::tree(&source.path.canonicalize()?, &into.join(&name))?;
        manifest.copy.push(Copied {
            name,
            worlds: source.worlds.clone(),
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
    let text = std::fs::read_to_string(backup.join(MANIFEST))?;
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
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        copy::tree(&from, &path).map_err(|e| {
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

#[cfg(test)]
mod tests;
