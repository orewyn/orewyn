//! The Rust files of the repository, read once for every check that looks into
//! code.

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

/// One Rust file.
pub(super) struct Source {
    /// Its path, relative to the root.
    pub(super) path: String,
    pub(super) text: String,
}

impl Source {
    /// Whether a person wrote it: a folder named `generated` holds the others.
    pub(super) fn is_hand_written(&self) -> bool {
        !self.path.split('/').any(|part| part == "generated")
    }

    /// Whether it is a test, a bench, or a plugin that a test loads.
    pub(super) fn is_test(&self) -> bool {
        self.path.starts_with("test/")
            || self.path.contains("/tests/")
            || self.path.contains("/benches/")
            || self.path.ends_with("tests.rs")
    }
}

/// Reports each file in which `find` gives lines that break a rule: `what` is there, and
/// `instead` is what to write.
pub(super) fn refuse<'a>(
    sources: impl Iterator<Item = &'a Source>,
    find: impl Fn(&Source) -> syn::Result<Vec<usize>>,
    what: &str,
    instead: &str,
    problems: &mut Vec<String>,
) -> Result<()> {
    for source in sources {
        let path = &source.path;
        let lines = find(source).with_context(|| format!("parsing {path}"))?;
        if !lines.is_empty() {
            let at: Vec<String> = lines.iter().map(ToString::to_string).collect();
            problems.push(format!(
                "{path}: {} {what}, at the lines {}: {instead}",
                lines.len(),
                at.join(", ")
            ));
        }
    }
    Ok(())
}

/// A file that a test writes out.
#[cfg(test)]
pub(super) fn source(path: &str, text: &str) -> Source {
    Source {
        path: path.to_owned(),
        text: text.to_owned(),
    }
}

/// Reads the files that git tracks and the new ones it does not ignore, in
/// path order.
pub(super) fn read(root: &Path) -> Result<Vec<Source>> {
    let out = super::git(root)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .args(["--", "*.rs"])
        .output()
        .context("git ls-files")?;
    ensure!(out.status.success(), "git ls-files failed");
    let mut paths: Vec<&str> = std::str::from_utf8(&out.stdout)?
        .split('\0')
        .filter(|p| !p.is_empty())
        .collect();
    paths.sort_unstable();
    paths
        .into_iter()
        // A file that is deleted but not yet staged is still listed.
        .filter(|path| root.join(path).is_file())
        .map(|path| {
            let text =
                fs::read_to_string(root.join(path)).with_context(|| format!("reading {path}"))?;
            Ok(Source {
                path: path.to_owned(),
                text,
            })
        })
        .collect()
}

/// The paths of every tracked file, separated by NUL.
pub(super) fn tracked(root: &Path) -> Result<String> {
    let out = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(root)
        .output()
        .context("git ls-files")?;
    ensure!(out.status.success(), "git ls-files failed");
    Ok(String::from_utf8(out.stdout)?)
}
