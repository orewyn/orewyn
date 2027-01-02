//! Keeping what the files that are not chunks hold now, for a copy that reads them later.

use std::io;

use super::{BackupSource, copy};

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
            // Also the file that a writer makes beside a chunk file, to replace it.
            let beside = from.extension().is_some_and(|e| e == "tmp");
            if copy::holds_chunks(from) || beside && copy::holds_chunks(&from.with_extension("")) {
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

pub(super) fn unpin(sources: &[BackupSource]) {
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
