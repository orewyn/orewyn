//! `cargo xtask commit-msg <file>`: CI runs it on the title of a pull request. A subject is a
//! conventional commit, and a `fix` commit changes a test.

use std::fs;
use std::process::Command;

use anyhow::{Context, Result, ensure};

/// Conventional commit types.
const COMMIT_TYPES: [&str; 11] = [
    "feat", "fix", "docs", "style", "refactor", "perf", "test", "build", "ci", "chore", "revert",
];

/// How a line that declares a test starts.
const TEST_ATTRIBUTES: [&str; 3] = ["#[test]", "#[tokio::test]", "#[tokio::test("];

pub(crate) fn run(args: &[String]) -> Result<()> {
    let file = args
        .first()
        .context("usage: cargo xtask commit-msg <message file>")?;
    let message = fs::read_to_string(file)?;
    let subject = message
        .lines()
        .find(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .unwrap_or_default();
    if subject.starts_with("Merge ") {
        return Ok(());
    }
    let kind = kind(subject);
    ensure!(
        kind.is_some(),
        "the subject {subject:?} is not a conventional commit, such as `feat(api): add paging`"
    );
    if kind == Some("fix") {
        ensure!(
            changes_a_test(&staged_diff()?),
            "a fix commit carries a regression test that fails without the fix"
        );
    }
    Ok(())
}

/// The type of a conventional commit subject, or `None` when it is not one.
fn kind(subject: &str) -> Option<&str> {
    let kind = subject.split([':', '(', '!']).next()?;
    (COMMIT_TYPES.contains(&kind) && subject.contains(": ")).then_some(kind)
}

fn staged_diff() -> Result<String> {
    let output = Command::new("git")
        .args(["diff", "--cached", "--unified=0"])
        .output()
        .context("running git diff")?;
    ensure!(output.status.success(), "git diff failed");
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Whether the diff adds a line to a test: a file under `tests/`, or a line
/// that declares a test.
fn changes_a_test(diff: &str) -> bool {
    diff.lines().any(|line| {
        let in_test_folder = line
            .strip_prefix("+++ b/")
            .is_some_and(|path| path.split('/').any(|part| part == "tests"));
        let declares_test = line.strip_prefix('+').is_some_and(|added| {
            TEST_ATTRIBUTES
                .iter()
                .any(|attribute| added.trim_start().starts_with(attribute))
        });
        in_test_folder || declares_test
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conventional_subject_has_a_type() {
        assert_eq!(kind("feat(api): add paging"), Some("feat"));
        assert_eq!(kind("fix!: close the file"), Some("fix"));
        assert_eq!(kind("added paging"), None);
        assert_eq!(kind("feature: add paging"), None);
    }

    #[test]
    fn a_test_file_or_a_test_attribute_counts_as_a_test() {
        assert!(changes_a_test("+++ b/crates/a/tests/it/paging.rs"));
        assert!(changes_a_test("+    #[test]"));
        assert!(!changes_a_test("+++ b/crates/a/src/lib.rs\n+let a = 1;"));
    }

    #[test]
    fn a_tokio_test_counts_as_a_test() {
        assert!(changes_a_test("+    #[tokio::test]"));
        assert!(changes_a_test(
            "+    #[tokio::test(flavor = \"multi_thread\")]"
        ));
    }
}
