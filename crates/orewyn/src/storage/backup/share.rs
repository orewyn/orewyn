//! Taking no second copy of a file that the backup before holds too
//! ([ADR-3753](../../../../../docs/adr/ADR-3753-backups-link-files-that-did-not-change.md)).
//! A link is only ever made from one backup to the next, never from what an instance writes.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use super::{BackupSource, MANIFEST, Manifest, list};
use crate::storage::file::{MAX_JSON, read_text_within};

/// The newest complete backup of a folder.
pub(super) struct Before(Option<(PathBuf, Manifest)>);

impl Before {
    /// One that cannot be read shares nothing: the new backup is then a plain copy.
    pub(super) fn of(folder: &Path) -> Self {
        let read = || {
            let backup = folder.join(list(folder).ok()?.pop()?);
            let text = read_text_within(&backup.join(MANIFEST), MAX_JSON).ok()?;
            Some((backup, toml::from_str(&text).ok()?))
        };
        Self(read())
    }

    /// Its copy of `source`, if it has one.
    pub(super) fn copy_of(&self, source: &BackupSource) -> Option<PathBuf> {
        let (backup, manifest) = self.0.as_ref()?;
        let index = manifest.copy.iter().position(|copied| {
            copied.database == source.database
                && copied.worlds.iter().any(|w| source.worlds.contains(w))
        })?;
        // Never a path from the file: the copy is named by its place in the list.
        Some(backup.join(index.to_string()))
    }
}

/// The file of `before` that stands where `to` stands in `root`.
pub(super) fn beside(before: &Path, root: &Path, to: &Path) -> PathBuf {
    match to.strip_prefix(root) {
        // Joining an empty path would end the name of a one-file world with a slash.
        Ok(inside) if !inside.as_os_str().is_empty() => before.join(inside),
        _ => before.to_owned(),
    }
}

/// Copies the file `from` to `to`, or links `to` to `before` where that holds the same. A file
/// system without links, or a file with as many as it takes, gets a copy.
pub(super) fn file(from: &Path, to: &Path, before: Option<&Path>) -> io::Result<()> {
    if let Some(before) = before
        && unchanged(from, before)
        && std::fs::hard_link(before, to).is_ok()
    {
        return Ok(());
    }
    std::fs::copy(from, to).map(drop)
}

/// Replaces the snapshot `made` of a database by a link to `before` where that holds the same.
pub(super) fn database(made: &Path, before: &Path) -> io::Result<()> {
    let link = made.with_extension("link");
    if unchanged(made, before) && std::fs::hard_link(before, &link).is_ok() {
        std::fs::rename(&link, made)?;
    }
    Ok(())
}

/// Whether `before` is a file with the content and the permissions of `now`. Only the content
/// counts, never a time: a clock may move, and a crash may lose what was written. The
/// permissions count so that a database stays as private as a new copy of it.
fn unchanged(now: &Path, before: &Path) -> bool {
    let compare = || -> io::Result<bool> {
        let (new, old) = (std::fs::metadata(now)?, std::fs::symlink_metadata(before)?);
        let alike = old.is_file() && old.len() == new.len();
        Ok(alike && old.permissions() == new.permissions() && same_content(now, before)?)
    };
    // What cannot be read is copied, and the copy reports why it cannot.
    compare().unwrap_or(false)
}

/// Whether two files of one length hold the same bytes.
fn same_content(a: &Path, b: &Path) -> io::Result<bool> {
    let (mut a, mut b) = (File::open(a)?, File::open(b)?);
    let (mut left, mut right) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    loop {
        let read = a.read(&mut left)?;
        if read == 0 {
            return Ok(true);
        }
        let (Some(left), Some(right)) = (left.get(..read), right.get_mut(..read)) else {
            return Ok(false);
        };
        b.read_exact(right)?;
        if left != right {
            return Ok(false);
        }
    }
}
