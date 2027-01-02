//! Copying a world, which may be a folder or one file.

use std::io;
use std::path::Path;

use super::share;

/// The folder inside a source that holds its pinned files.
pub(super) const PINNED: &str = "orewyn-snapshot";

/// Whether `file` is chunk storage. It is written in place, and not while a backup copies.
pub(super) fn holds_chunks(file: &Path) -> bool {
    let kind = file.extension().and_then(|e| e.to_str());
    kind.is_some_and(|e| ["mca", "mcc", "linear", "slime", "polar"].contains(&e))
}

/// Puts the world at `from` into a backup at `to`, sharing what `before` holds too. Where the
/// world is pinned, only its chunk files are read from the world itself.
pub(super) fn world(from: &Path, to: &Path, before: Option<&Path>) -> io::Result<()> {
    let put = |file: &Path, into: &Path| {
        let old = before.map(|before| share::beside(before, to, into));
        share::file(file, into, old.as_deref())
    };
    let pinned = from.join(PINNED);
    if !pinned.is_dir() {
        return each(from, to, &put);
    }
    each(from, to, &|file, into| {
        if holds_chunks(file) {
            put(file, into)?;
        }
        Ok(())
    })?;
    each(&pinned, to, &put)
}

/// Copies `from` to `to`, which may not exist yet, without what is pinned in it.
pub(super) fn tree(from: &Path, to: &Path) -> io::Result<()> {
    each(from, to, &|from, to| std::fs::copy(from, to).map(drop))
}

/// Makes the folders of `from` in `to` and calls `file` for each of its files. A file that goes
/// while this runs, such as the temporary file of an atomic write, is left out, and so is the
/// session lock of a world. A link inside a world is not followed: the copy fails, because a
/// backup without what it points at would look whole.
pub(super) fn each(
    from: &Path,
    to: &Path,
    file: &dyn Fn(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    let kind = std::fs::symlink_metadata(from)?.file_type();
    if kind.is_file() {
        return file(from, to);
    }
    if !kind.is_dir() {
        return Err(io::Error::other(format!(
            "{} is a link or a special file, which a backup cannot hold",
            from.display()
        )));
    }
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let name = entry?.file_name();
        if name == "session.lock" || name == PINNED {
            continue;
        }
        match each(&from.join(&name), &to.join(&name), file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            done => done?,
        }
    }
    Ok(())
}
