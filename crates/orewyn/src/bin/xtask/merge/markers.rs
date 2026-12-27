//! A pull request whose files hold conflict markers is not merged
//! ([ADR-0704](../../../docs/adr/ADR-0704-no-merge-with-conflict-markers.md)).

use std::path::Path;

use anyhow::{Result, ensure};

use super::build::git;
use crate::markers;

/// Fails when a file that `head` changes holds conflict markers. Only those
/// files, so that a main with markers does not hold the merge that fixes it.
pub(super) fn refuse(root: &Path, main: &str, head: &str) -> Result<()> {
    let range = format!("{main}...{head}");
    let diff = ["diff", "--name-only", "-z", "--diff-filter=d", &range];
    let changed = git(root, &diff)?;
    let changed: Vec<&str> = changed.split_terminator('\0').collect();
    // Without a path, git grep would read every file.
    if changed.is_empty() {
        return Ok(());
    }
    let found = markers::find(root, Some(head), &changed)?;
    ensure!(
        found.is_empty(),
        "the pull request holds merge conflict markers. Solve the conflicts and push:\n  {}",
        found.join("\n  ")
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::refuse;
    use crate::markers::tests::{commit, repository, run};

    #[test]
    fn only_the_markers_of_the_pull_request_hold_it() {
        let conflict = "<<<<<<< HEAD\n";
        let dir = repository(&[("old", conflict)]).unwrap();
        let root = dir.path();
        run(root, &["branch", "main-then"]).unwrap();
        commit(root, &[("clean", "text\n")]).unwrap();
        assert!(refuse(root, "main-then", "HEAD").is_ok());
        commit(root, &[("new [1]", conflict)]).unwrap();
        let refused = refuse(root, "main-then", "HEAD").unwrap_err().to_string();
        assert!(refused.contains("new [1]:1:"), "{refused}");
        assert!(!refused.contains(":old:"), "{refused}");
    }
}
