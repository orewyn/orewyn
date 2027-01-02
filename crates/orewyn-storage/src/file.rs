//! Writing a whole file so that a crash leaves the old one or the new one, and the free
//! space of the disk that it goes to.

use std::fs::{File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};

/// The most bytes of a gzip NBT file that is read: `level.dat`, player data, `data/*.dat`.
pub const MAX_DAT: u64 = 64 << 20;
/// The most bytes of a JSON file of a world or a backup that is read.
pub const MAX_JSON: u64 = 16 << 20;
/// The most bytes of a whole-world file, which is read and written whole.
pub const MAX_WORLD: u64 = 1 << 30;

/// The content of the file at `path`, of at most `max` bytes: a world from somewhere else can
/// hold a file of any size. A larger file is refused before it is read.
///
/// # Errors
///
/// The file cannot be read, or it is over the limit.
pub fn read_within(path: &Path, max: u64) -> io::Result<Vec<u8>> {
    let file = File::open(path)?;
    let len = file.metadata()?.len();
    check_size(len, max)?;
    let mut bytes = Vec::with_capacity(usize::try_from(len).unwrap_or(0));
    // The limit again: the file can grow, and a device reports no length.
    file.take(max.saturating_add(1)).read_to_end(&mut bytes)?;
    check_size(bytes.len() as u64, max)?;
    Ok(bytes)
}

/// As [`read_within`], of a text file.
///
/// # Errors
///
/// As [`read_within`], or the file is not UTF-8.
pub fn read_text_within(path: &Path, max: u64) -> io::Result<String> {
    String::from_utf8(read_within(path, max)?)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Refuses a file of `len` bytes that is over `max`.
///
/// # Errors
///
/// `len` is over `max`.
pub fn check_size(len: u64, max: u64) -> io::Result<()> {
    if len > max {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("the file is over the size limit of {max} bytes"),
        ));
    }
    Ok(())
}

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
        file.sync_all()?;
        #[cfg(feature = "trace")]
        crate::trace::record(crate::trace::Step::SyncFile(temp.clone()));
        Ok(())
    });
    if let Err(e) = written.and_then(|()| std::fs::rename(&temp, path)) {
        // The write failed already: a temporary file that stays behind is only clutter.
        let _ = std::fs::remove_file(&temp);
        return Err(e);
    }
    #[cfg(feature = "trace")]
    crate::trace::record(crate::trace::Step::Rename(path.to_owned()));
    // Only Unix can sync a folder.
    #[cfg(unix)]
    File::open(parent)?.sync_all()?;
    #[cfg(all(unix, feature = "trace"))]
    crate::trace::record(crate::trace::Step::SyncFolder(parent.to_owned()));
    Ok(())
}

/// [`write_atomic`] of `text`, unless `path` already holds it.
///
/// # Errors
///
/// As [`write_atomic`].
pub fn write_changed(path: &Path, text: &str) -> io::Result<()> {
    let size = u64::try_from(text.len()).ok();
    let same_size = std::fs::metadata(path).is_ok_and(|m| Some(m.len()) == size);
    if same_size && std::fs::read(path)? == text.as_bytes() {
        return Ok(());
    }
    write_atomic(path, text.as_bytes())
}

/// Options to write a file that, if the open creates it, only the instance user can read.
// ponytail: on Windows the file takes the folder's access list; set an owner-only list there
// when Windows hosting needs it.
#[must_use]
pub fn private_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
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

/// Opens a file that is written in place, which may not be a link: a world from somewhere
/// else could point it at any file of the instance's user.
///
/// # Errors
///
/// `path` is a link, or the open fails.
pub fn open_no_link(options: &OpenOptions, path: &Path) -> io::Result<File> {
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
#[cfg(unix)]
#[must_use]
pub fn usable(path: &Path) -> Option<u64> {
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

/// `None`: `std` cannot ask Windows.
///
/// `ponytail:` no warning of a nearly full disk on Windows. Upgrade path:
/// `GetDiskFreeSpaceExW` through a crate, once Windows is a supported platform.
#[cfg(not(unix))]
#[must_use]
pub const fn usable(_path: &Path) -> Option<u64> {
    None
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
