//! The contract generator of orewyn: it reads WIT and writes the Rust code
//! of contracts (traits, adapters, proxies) and the guest bindings of
//! worlds. `cargo xtask contracts` runs it on the platform's `wit/`, and
//! `cargo orewyn build` runs it on a plugin's own WIT
//! ([ADR 0088](../../docs/adr/0088-the-contract-generator-is-a-crate.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![allow(
    clippy::missing_errors_doc,
    clippy::must_use_candidate,
    reason = "a library of developer tools: its errors are anyhow errors with context"
)]

pub mod emit;
pub mod guest;
mod mark;
pub mod model;
pub mod plugin;
pub mod ty;
mod typed;

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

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

/// Formats with rustfmt when the text parses; the guest bindings are
/// large and rustfmt can give up on them, so fall back to the raw text.
pub fn rustfmt_or_raw(text: &str) -> String {
    rustfmt(text).unwrap_or_else(|_| text.to_owned())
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
