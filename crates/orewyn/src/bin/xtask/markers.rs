//! No tracked file holds the markers of a merge conflict
//! ([ADR-0706](../../docs/adr/ADR-0706-no-merge-with-conflict-markers.md)).
//! `cargo xtask check` reads the working tree and `cargo xtask merge` the files
//! that a pull request changes.

use std::path::Path;

use anyhow::{Result, ensure};

use crate::standards::git;

/// The start, base and end of a conflict. A line of `=` alone also underlines a
/// heading, and no conflict is without the others.
const MARKER: &str = r"^(<{7}|\|{7}|>{7})([[:space:]]|$)";

/// Each line with a marker, as `path:line:text`, or `tree:path:line:text` for a
/// commit. Searches the tracked files of the working tree, or those of `tree`,
/// and only `paths` when some are given.
pub(crate) fn find(root: &Path, tree: Option<&str>, paths: &[&str]) -> Result<Vec<String>> {
    let output = git(root)
        .args(["--literal-pathspecs", "grep", "-nIE", MARKER])
        .args(tree)
        .arg("--")
        .args(paths)
        .output()?;
    // git grep exits with 1 when nothing matches.
    ensure!(
        matches!(output.status.code(), Some(0 | 1)),
        "git grep failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let found = String::from_utf8_lossy(&output.stdout);
    Ok(found.lines().map(str::to_owned).collect())
}

#[cfg(test)]
pub(crate) mod tests;
