use std::fs;
use std::path::Path;

use super::{check, git};

/// A repository whose one commit states link version 5.
fn repository() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("crates")).unwrap();
    let source = "pub const VERSION: Version = Version(5);\n";
    fs::write(root.join("crates/versions.rs"), source).unwrap();
    run(root, &["init", "--quiet"]);
    run(root, &["add", "."]);
    run(
        root,
        &["commit", "--quiet", "--no-verify", "-m", "chore: release"],
    );
    dir
}

fn run(root: &Path, args: &[&str]) {
    let settings = [
        "user.name=test",
        "user.email=test@example.invalid",
        "commit.gpgsign=false",
        "tag.gpgsign=false",
    ];
    let mut command = git(root);
    for setting in settings {
        command.args(["-c", setting]);
    }
    assert!(command.args(args).status().unwrap().success(), "{args:?}");
}

/// The problems when the working tree states `oldest`.
fn problems(root: &Path, oldest: u16) -> Vec<String> {
    fs::create_dir_all(root.join("crates")).unwrap();
    let source = format!("pub const OLDEST: Version = Version({oldest});\n");
    fs::write(root.join("crates/oldest.rs"), source).unwrap();
    run(root, &["add", "crates/oldest.rs"]);
    let mut problems = Vec::new();
    check(root, true, &mut problems).unwrap();
    problems
}

#[test]
fn oldest_is_at_most_the_version_of_the_release_tag() {
    let dir = repository();
    run(dir.path(), &["tag", "v0.1.0"]);
    assert!(problems(dir.path(), 4).is_empty());
    assert!(problems(dir.path(), 5).is_empty());
    let above = problems(dir.path(), 6);
    assert!(
        above[0].contains("OLDEST is 6, above link version 5"),
        "{above:?}"
    );
}

#[test]
fn a_pre_release_is_no_release() {
    let dir = repository();
    run(dir.path(), &["tag", "v0.1.0-rc.1"]);
    assert!(problems(dir.path(), 6).is_empty());
}

#[test]
fn a_clone_without_tags_is_not_a_repository_without_releases() {
    let origin = repository();
    let dir = tempfile::tempdir().unwrap();
    let from = origin.path().to_str().unwrap();
    run(
        dir.path(),
        &["clone", "--quiet", "--no-tags", from, "clone"],
    );
    let clone = dir.path().join("clone");
    assert!(problems(&clone, 6).is_empty());
    run(origin.path(), &["tag", "v0.1.0"]);
    let missing = problems(&clone, 4);
    assert!(missing[0].contains("git fetch --tags"), "{missing:?}");
}
