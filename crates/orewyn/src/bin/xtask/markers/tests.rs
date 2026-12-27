use std::fs;
use std::path::Path;

use anyhow::{Result, ensure};
use tempfile::TempDir;

use super::find;
use crate::standards::git;

/// A repository with one commit of `files`.
pub(crate) fn repository(files: &[(&str, &str)]) -> Result<TempDir> {
    let dir = tempfile::tempdir()?;
    run(dir.path(), &["init", "--quiet"])?;
    commit(dir.path(), files)?;
    Ok(dir)
}

pub(crate) fn commit(root: &Path, files: &[(&str, &str)]) -> Result<()> {
    for (name, text) in files {
        fs::write(root.join(name), text)?;
    }
    run(root, &["add", "--all"])?;
    run(root, &["commit", "--quiet", "--no-verify", "-m", "test"])
}

pub(crate) fn run(root: &Path, args: &[&str]) -> Result<()> {
    let identity = ["-c", "user.name=t", "-c", "user.email=t@example.invalid"];
    let status = git(root)
        .args(identity)
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .status()?;
    ensure!(status.success(), "git {args:?} failed");
    Ok(())
}

#[test]
fn each_marker_of_a_tracked_file_is_found() {
    let conflict = "<<<<<<< HEAD\na\n||||||| base\n=======\nb\n>>>>>>> main\n";
    let dir = repository(&[
        ("a.rs", conflict),
        // A heading, a longer rule and a marker in the middle of a line.
        ("b.md", "Title\n=======\n<<<<<<<<<<\nsay \"<<<<<<< x\"\n"),
    ])
    .unwrap();
    fs::write(dir.path().join("untracked"), conflict).unwrap();
    let expected = [
        "a.rs:1:<<<<<<< HEAD",
        "a.rs:3:||||||| base",
        "a.rs:6:>>>>>>> main",
    ];
    assert_eq!(find(dir.path(), None, &[]).unwrap(), expected);
}
