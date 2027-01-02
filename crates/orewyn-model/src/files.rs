//! Writing a whole file so that a crash or a power loss leaves the old one or the new one.

use std::fs::File;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;
#[cfg(any(test, feature = "trace"))]
pub mod trace;

/// Writes `bytes` to a temporary file beside `path`, syncs it, renames it over `path` and syncs
/// the folder. Returns when the new file is on disk.
///
/// # Errors
///
/// Fails if any step fails; `path` then still has its old content.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    replace(path, |file| file.write_all(bytes))
}

/// As [`write_atomic`], with the content of the file at `from`, which is not read whole into
/// memory.
///
/// # Errors
///
/// As [`write_atomic`], or `from` cannot be read.
pub fn copy_atomic(from: &Path, to: &Path) -> io::Result<()> {
    let mut source = File::open(from)?;
    replace(to, |file| io::copy(&mut source, file).map(drop))
}

/// Creates the folder `dir` and those above it that are missing, and returns when their names
/// are on disk.
///
/// # Errors
///
/// A folder cannot be created or synced.
pub fn create_dir_synced(dir: &Path) -> io::Result<()> {
    let missing: Vec<&Path> = dir
        .ancestors()
        .take_while(|p| !p.as_os_str().is_empty() && !p.exists())
        .collect();
    std::fs::create_dir_all(dir)?;
    missing
        .iter()
        .rev()
        .try_for_each(|p| sync_folder(parent_of(p)))
}

/// Renames `from` to `to`, and returns when both names are on disk.
///
/// # Errors
///
/// The rename or the sync of a folder fails.
pub fn rename_synced(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::rename(from, to)?;
    sync_folder(parent_of(to))?;
    sync_folder(parent_of(from))
}

fn replace(path: &Path, fill: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let parent = parent_of(path);
    create_dir_synced(parent)?;
    let temp = temp_path(path)?;
    let written = create_fresh(&temp).and_then(|mut file| {
        fill(&mut file)?;
        file.sync_all()?;
        #[cfg(any(test, feature = "trace"))]
        trace::record(trace::Step::SyncFile(temp.clone()));
        Ok(())
    });
    if let Err(e) = written.and_then(|()| std::fs::rename(&temp, path)) {
        // The write failed already: a temporary file that stays behind is only clutter.
        let _ = std::fs::remove_file(&temp);
        return Err(e);
    }
    #[cfg(any(test, feature = "trace"))]
    trace::record(trace::Step::Rename(path.to_owned()));
    sync_folder(parent)
}

fn parent_of(path: &Path) -> &Path {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    }
}

/// Only Unix can sync a folder.
#[cfg(unix)]
fn sync_folder(folder: &Path) -> io::Result<()> {
    File::open(folder)?.sync_all()?;
    #[cfg(any(test, feature = "trace"))]
    trace::record(trace::Step::SyncFolder(folder.to_owned()));
    Ok(())
}

#[cfg(not(unix))]
#[expect(clippy::unnecessary_wraps, reason = "Unix can fail")]
fn sync_folder(_folder: &Path) -> io::Result<()> {
    Ok(())
}

/// Creates the file at `path` new, for writing. A file or link that is there, such as the
/// rest of a crashed write or a link out of a world from somewhere else, is removed, not
/// written through.
///
/// # Errors
///
/// What is there cannot be removed, or the file cannot be created.
pub fn create_fresh(path: &Path) -> io::Result<File> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    File::create_new(path)
}

/// `<path>.tmp`, in the same folder so that the rename stays on one file system.
fn temp_path(path: &Path) -> io::Result<PathBuf> {
    let mut name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the path has no file name"))?
        .to_owned();
    name.push(".tmp");
    Ok(path.with_file_name(name))
}
