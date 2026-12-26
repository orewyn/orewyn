//! Writing a whole file so that a crash leaves the old one or the new one, and the free
//! space of the disk that it goes to.

use std::fs::{File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

/// Writes `bytes` to a temporary file beside `path`, syncs it, renames it over `path` and syncs
/// the folder. Returns when the new file is on disk.
///
/// # Errors
///
/// Fails if any step fails; `path` then still has its old content.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    std::fs::create_dir_all(parent)?;
    let temp = temp_path(path)?;
    let written = create_fresh(&temp).and_then(|mut file| {
        file.write_all(bytes)?;
        file.sync_all()
    });
    if let Err(e) = written.and_then(|()| std::fs::rename(&temp, path)) {
        // The write failed already: a temporary file that stays behind is only clutter.
        let _ = std::fs::remove_file(&temp);
        return Err(e);
    }
    // Only Unix can sync a folder.
    #[cfg(unix)]
    File::open(parent)?.sync_all()?;
    Ok(())
}

/// Creates the file at `path` new, for writing. A file or link that is there, such as the
/// rest of a crashed write or a link out of a world from somewhere else, is removed, not
/// written through.
///
/// # Errors
///
/// What is there cannot be removed, or the file cannot be created.
pub(crate) fn create_fresh(path: &Path) -> io::Result<File> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    File::create_new(path)
}

/// Opens a file that is written in place, which may not be a link: a world from somewhere
/// else could point it at any file of the instance's user.
///
/// # Errors
///
/// `path` is a link, or the open fails.
pub(crate) fn open_no_link(options: &OpenOptions, path: &Path) -> io::Result<File> {
    // ponytail: the check and the open are two steps, enough for a link that a world brought
    // along. `O_NOFOLLOW` would also stop one that is planted while the instance runs.
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(io::Error::other(
            "it is a symbolic link, which is not written through",
        ));
    }
    options.open(path)
}

/// The bytes that the instance's user can still write on the disk of `path`, or of its
/// closest parent that exists. `None` if the system cannot say.
pub(crate) fn usable(path: &Path) -> Option<u64> {
    let found = path.ancestors().find_map(|p| {
        let p = if p.as_os_str().is_empty() {
            Path::new(".")
        } else {
            p
        };
        rustix::fs::statvfs(p).ok()
    })?;
    Some(found.f_bavail.saturating_mul(found.f_frsize))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_the_file_and_leaves_no_temporary() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("worlds/a.polar");
        write_atomic(&path, b"one").unwrap();
        write_atomic(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        assert!(!temp_path(&path).unwrap().exists());
    }

    #[test]
    fn a_failed_write_keeps_the_old_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a");
        write_atomic(&path, b"one").unwrap();
        // A folder where the temporary file must go makes the write fail.
        std::fs::create_dir(temp_path(&path).unwrap()).unwrap();
        assert!(write_atomic(&path, b"two").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"one");
    }
}
