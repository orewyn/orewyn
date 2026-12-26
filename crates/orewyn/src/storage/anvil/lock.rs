//! `session.lock`: vanilla and orewyn never open the same world at once.
//!
//! Vanilla holds a lock on the file with Java's `FileChannel.tryLock`, which is a POSIX
//! record lock (`fcntl`) on Linux and macOS. `std`'s `File::try_lock` is a `flock`, which
//! does not exclude the other, so on Unix this uses `fcntl` through `rustix`.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::links;
use crate::storage::anvil::world::WorldFolder;
use crate::storage::file::open_no_link;

/// What vanilla writes in the file: the snowman, as Java's `writeUTF` (a length, then the bytes).
const SNOWMAN: [u8; 5] = [0, 3, 0xE2, 0x98, 0x83];

/// A held `session.lock`. The lock ends when this is dropped, or when the process dies.
#[derive(Debug)]
pub struct SessionLock {
    _file: File,
    path: PathBuf,
}

impl SessionLock {
    /// Writes the snowman and takes the lock.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be written, or another process holds the lock (then the
    /// message names the file and says that the world is in use).
    pub fn acquire(path: &Path) -> Result<Self, AnvilError> {
        let mut options = OpenOptions::new();
        options.create(true).truncate(false).read(true).write(true);
        let mut file = open_no_link(&options, path).map_err(|e| AnvilError::io(path, e))?;
        try_lock(&file).map_err(|e| {
            if e.kind() == std::io::ErrorKind::WouldBlock {
                AnvilError::Invalid(format!(
                    "{} is locked: another process (vanilla or another orewyn instance) has this world open",
                    path.display()
                ))
            } else {
                AnvilError::io(path, e)
            }
        })?;
        file.set_len(0).map_err(|e| AnvilError::io(path, e))?;
        file.write_all(&SNOWMAN)
            .and_then(|()| file.sync_data())
            .map_err(|e| AnvilError::io(path, e))?;
        Ok(Self {
            _file: file,
            path: path.to_owned(),
        })
    }

    /// The file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(unix)]
fn try_lock(file: &File) -> std::io::Result<()> {
    rustix::fs::fcntl_lock(file, rustix::fs::FlockOperation::NonBlockingLockExclusive).map_err(
        |e| {
            if e == rustix::io::Errno::AGAIN || e == rustix::io::Errno::ACCESS {
                std::io::ErrorKind::WouldBlock.into()
            } else {
                e.into()
            }
        },
    )
}

#[cfg(not(unix))]
fn try_lock(file: &File) -> std::io::Result<()> {
    file.try_lock().map_err(|e| match e {
        std::fs::TryLockError::WouldBlock => std::io::ErrorKind::WouldBlock.into(),
        std::fs::TryLockError::Error(e) => e,
    })
}

/// The session lock of a folder, shared with whoever in this process holds it already: the
/// dimensions of one save share one lock. A new lock is refused for a world with a linked
/// folder that `allowed_links` does not hold.
pub(crate) fn shared_lock(
    locks: &mut BTreeMap<PathBuf, Weak<SessionLock>>,
    folder: &WorldFolder,
    allowed_links: &[PathBuf],
) -> Result<Arc<SessionLock>, AnvilError> {
    let root =
        std::fs::canonicalize(folder.root()).map_err(|e| AnvilError::io(folder.root(), e))?;
    if let Some(held) = locks.get(&root).and_then(Weak::upgrade) {
        return Ok(held);
    }
    // Before the first write to the folder: what takes this lock writes the world.
    links::check(&root, allowed_links)?;
    let new = Arc::new(SessionLock::acquire(&folder.session_lock())?);
    locks.insert(root, Arc::downgrade(&new));
    Ok(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_writes_the_snowman() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.lock");
        let lock = SessionLock::acquire(&path).unwrap();
        assert_eq!(std::fs::read(lock.path()).unwrap(), SNOWMAN);
    }

    #[test]
    fn the_lock_can_be_taken_again_after_it_is_dropped() {
        // POSIX record locks belong to the process, so the refusal of a second holder
        // is tested across processes in `tests/session_lock.rs`.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.lock");
        drop(SessionLock::acquire(&path).unwrap());
        assert!(SessionLock::acquire(&path).is_ok());
    }
}
