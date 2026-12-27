//! A pull request that passes alone can still break `cargo xtask` on main, and
//! without it no check and no merge runs. So the merge builds `xtask` from the
//! pull request merged into main, with `xtask`'s own features
//! ([ADR-0391](../../../docs/adr/ADR-0391-the-merge-builds-xtask.md)).

use std::path::Path;
use std::process::Command;

use anyhow::{Context as _, Result, ensure};

pub(super) const MAIN: &str = "refs/merge-check/main";
pub(super) const HEAD: &str = "refs/merge-check/head";

/// Fetches main and pull request `number` as [`MAIN`] and [`HEAD`].
pub(super) fn fetch(root: &Path, number: u64) -> Result<()> {
    let main = format!("+main:{MAIN}");
    let head = format!("+pull/{number}/head:{HEAD}");
    git(root, &["fetch", "-q", "origin", &main, &head])?;
    Ok(())
}

/// Fails when merging [`HEAD`] would stop `xtask` from building.
pub(super) fn xtask_still_builds(root: &Path) -> Result<()> {
    // Conflicts are GitHub's to report: it refuses the merge.
    let Ok(tree) = git(root, &["merge-tree", "--write-tree", MAIN, HEAD]) else {
        return Ok(());
    };
    let merged = git(
        root,
        &["commit-tree", tree.trim(), "-p", MAIN, "-m", "merge check"],
    )?;
    let checkout = root.join("target/merge-check");
    let path = checkout.to_str().context("the path is not UTF-8")?;
    // Left behind by a run that was stopped; there is usually none.
    let _ = git(root, &["worktree", "remove", "--force", path]);
    git(
        root,
        &["worktree", "add", "-q", "--detach", path, merged.trim()],
    )?;
    let verdict = verdict(
        |commit| {
            git(&checkout, &["checkout", "-q", "--detach", commit])?;
            build(root, &checkout)
        },
        merged.trim(),
    );
    git(root, &["worktree", "remove", "--force", path])?;
    verdict
}

/// A main that is already broken holds no merge
/// ([ADR-0243](../../../docs/adr/ADR-0243-a-failing-main-does-not-pause-merges.md)).
fn verdict(mut builds: impl FnMut(&str) -> Result<bool>, merged: &str) -> Result<()> {
    ensure!(
        builds(merged)? || !builds(MAIN)?,
        "merged into main, this pull request stops `cargo xtask` from building (the errors \
         are above). Merge main into your branch and fix it. Code outside `protocol` and \
         `edge` must build without the `java` feature"
    );
    Ok(())
}

/// Builds in the target folder of `root`, so the dependencies are built once.
fn build(root: &Path, checkout: &Path) -> Result<bool> {
    eprintln!("merge: building xtask as it will be on main");
    let status = Command::new(env!("CARGO"))
        .current_dir(checkout)
        .args(["check", "--package", "orewyn", "--no-default-features"])
        .args(["--features", "xtask", "--bin", "xtask"])
        .env("CARGO_TARGET_DIR", root.join("target"))
        .status()
        .context("building xtask")?;
    Ok(status.success())
}

pub(super) fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .context("running git")?;
    ensure!(
        output.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::{MAIN, verdict};

    #[test]
    fn a_merge_is_held_only_when_it_is_what_breaks_the_build() {
        let holds = |merged_builds: bool, main_builds: bool| {
            let builds = |commit: &str| {
                Ok(if commit == MAIN {
                    main_builds
                } else {
                    merged_builds
                })
            };
            verdict(builds, "merged").is_err()
        };
        assert!(holds(false, true));
        assert!(!holds(true, true));
        assert!(!holds(false, false), "a broken main does not pause merges");
    }
}
