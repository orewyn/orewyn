//! The hand-written Rust files of the repository, read once for every check
//! that looks into code. A folder named `generated` is exempt.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};

/// One hand-written Rust file.
pub(super) struct Source {
    /// Its path, relative to the root.
    pub(super) path: String,
    pub(super) text: String,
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
        .filter(|p| !p.is_empty() && !p.split('/').any(|part| part == "generated"))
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
