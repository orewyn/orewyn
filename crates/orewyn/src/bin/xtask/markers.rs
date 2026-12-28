//! No tracked file holds the markers of a merge conflict
//! ([ADR-0706](../../docs/adr/ADR-0706-no-merge-with-conflict-markers.md)).
//! `cargo xtask check` reads the working tree, and so the merge queue does.

use std::path::Path;

use anyhow::{Result, ensure};

use crate::standards::git;

/// The start, base and end of a conflict. A line of `=` alone also underlines a
/// heading, and no conflict is without the others.
const MARKER: &str = r"^(<{7}|\|{7}|>{7})([[:space:]]|$)";

/// Each line with a marker in a tracked file of the working tree, as
/// `path:line:text`.
pub(crate) fn find(root: &Path) -> Result<Vec<String>> {
    let output = git(root).args(["grep", "-nIE", MARKER]).output()?;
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
mod tests;
