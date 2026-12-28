//! Formatting generated files and listing existing ones.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anyhow::Result;

use crate::files;

/// The files that `dir` does not hold as `files` says, then the `.rs` files of `dir` that are
/// not among them.
pub fn stale(dir: &Path, files: &BTreeMap<String, String>) -> Result<Vec<String>> {
    let mut stale: Vec<String> = files
        .iter()
        .filter(|(n, c)| fs::read_to_string(dir.join(n)).ok().as_deref() != Some(c.as_str()))
        .map(|(n, _)| n.clone())
        .collect();
    stale.extend(list_rs(dir)?.into_iter().filter(|f| !files.contains_key(f)));
    Ok(stale)
}

/// Every `.rs` file below `dir`, as a path relative to it with `/`.
fn list_rs(dir: &Path) -> Result<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    if !dir.exists() {
        return Ok(out);
    }
    for path in files::walk(dir, &[])? {
        if path.extension().is_some_and(|x| x == "rs") {
            out.insert(path.strip_prefix(dir)?.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(out)
}

pub use orewyn::tools::witgen::rustfmt;
