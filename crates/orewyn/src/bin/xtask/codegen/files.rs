//! Formatting generated files and listing existing ones.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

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

/// Formats Rust source with `rustfmt`, edition 2024.
pub fn rustfmt(source: &str) -> Result<String> {
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout", "--quiet"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("could not run rustfmt")?;
    child
        .stdin
        .take()
        .context("rustfmt stdin")?
        .write_all(source.as_bytes())?;
    let output = child.wait_with_output()?;
    if !output.status.success() {
        let dump = dump_failed(source).map_or_else(
            |e| format!("source not written: {e}"),
            |path| format!("source written to {}", path.display()),
        );
        bail!(
            "rustfmt failed ({}); {dump}:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(String::from_utf8(output.stdout)?)
}

/// Keeps the source that rustfmt refused in a new file of the temporary
/// directory. The name is random and the file is created new, so nothing that
/// another user put there is written to.
fn dump_failed(source: &str) -> std::io::Result<PathBuf> {
    let mut file = tempfile::Builder::new()
        .prefix("orewyn-codegen-failed-")
        .suffix(".rs")
        .tempfile()?;
    file.write_all(source.as_bytes())?;
    Ok(file.into_temp_path().keep()?)
}

#[cfg(all(test, unix))]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    #[test]
    fn a_link_at_the_old_dump_name_is_not_followed() {
        let victim = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(victim.path(), "keep me").unwrap();
        let link = std::env::temp_dir().join("orewyn-codegen-failed.rs");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(victim.path(), &link).unwrap();
        let error = super::rustfmt("fn (").unwrap_err().to_string();
        let kept = std::fs::read_to_string(victim.path()).unwrap();
        std::fs::remove_file(&link).unwrap();
        assert_eq!(kept, "keep me");
        let dump = error.split("source written to ").nth(1).unwrap();
        let dump = dump.split(":\n").next().unwrap();
        assert_eq!(std::fs::read_to_string(dump).unwrap(), "fn (");
        std::fs::remove_file(dump).unwrap();
    }
}
