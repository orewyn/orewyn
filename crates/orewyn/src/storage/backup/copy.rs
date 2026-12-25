//! Copying a world, which may be a folder or one file.

use std::io;
use std::path::Path;

/// Copies `from` to `to`, which does not exist yet. A file that goes while the copy runs, such
/// as the temporary file of an atomic write, is left out. Links are not followed, and the
/// session lock of a world is not part of it.
pub(super) fn tree(from: &Path, to: &Path) -> io::Result<()> {
    let kind = std::fs::symlink_metadata(from)?.file_type();
    if kind.is_file() {
        return std::fs::copy(from, to).map(drop);
    }
    if !kind.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let name = entry?.file_name();
        if name == "session.lock" {
            continue;
        }
        match tree(&from.join(&name), &to.join(&name)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            done => done?,
        }
    }
    Ok(())
}
