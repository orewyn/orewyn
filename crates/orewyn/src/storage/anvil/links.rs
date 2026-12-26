//! Linked folders inside a world
//! ([ADR-0654](../../../../../docs/adr/ADR-0654-linked-folders-of-a-world-need-approval.md)).

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use crate::storage::anvil::error::AnvilError;

/// Refuses a world with a link to a folder that is neither inside the world nor inside a
/// folder of `allowed`: a world from somewhere else can hold one, and a save would write
/// there. Allowed folders are searched too, since a save writes into them.
///
/// # Errors
///
/// There is such a link, or a folder of the world cannot be listed.
pub(crate) fn check(world: &Path, allowed: &[PathBuf]) -> Result<(), AnvilError> {
    let root = std::fs::canonicalize(world).map_err(|e| AnvilError::io(world, e))?;
    // A folder that is not there allows nothing.
    let allowed: Vec<PathBuf> = allowed
        .iter()
        .filter_map(|a| std::fs::canonicalize(a).ok())
        .chain([root.clone()])
        .collect();
    let mut seen = BTreeSet::new();
    let mut todo = vec![root];
    while let Some(dir) = todo.pop() {
        if !seen.insert(dir.clone()) {
            continue;
        }
        for (path, is_link) in folders(&dir).map_err(|e| AnvilError::io(&dir, e))? {
            if !is_link {
                todo.push(path);
                continue;
            }
            // A link to a file, or to nothing, leads no write into a folder.
            let Ok(target) = std::fs::canonicalize(&path) else {
                continue;
            };
            if !target.is_dir() {
                continue;
            }
            if !allowed.iter().any(|a| target.starts_with(a)) {
                // Names from the world may hold line breaks: escape them.
                let [path, target] =
                    [&path, &target].map(|p| p.display().to_string().escape_debug().to_string());
                return Err(AnvilError::Invalid(format!(
                    "`{path}` is a link to the folder `{target}` outside the world, and a save \
                     would write there. If you made the link, add that folder to \
                     `worlds.allowed-links`; if it came with the world, remove it"
                )));
            }
            todo.push(target);
        }
    }
    Ok(())
}

/// The folders and links in `dir`, each with whether it is a link.
fn folders(dir: &Path) -> io::Result<Vec<(PathBuf, bool)>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        // A folder that cannot be entered either, such as `lost+found` of a disk, takes no
        // write. One that can is refused: it may hide a link.
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied && !can_enter(dir) => {
            return Ok(Vec::new());
        }
        Err(e) => return Err(e),
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() || kind.is_symlink() {
            found.push((entry.path(), kind.is_symlink()));
        }
    }
    Ok(found)
}

/// Whether a path through `dir` can be followed.
fn can_enter(dir: &Path) -> bool {
    let inside = std::fs::symlink_metadata(dir.join("."));
    !inside.is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied)
}
