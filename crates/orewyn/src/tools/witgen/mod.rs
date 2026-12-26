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
        let dump = std::env::temp_dir().join("orewyn-codegen-failed.rs");
        let _ = std::fs::write(&dump, source);
        bail!(
            "rustfmt failed ({}); source written to {}:\n{}",
            output.status,
            dump.display(),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(String::from_utf8(output.stdout)?)
}

/// Formats with rustfmt when the text parses; the guest bindings are
/// large and rustfmt can give up on them, so fall back to the raw text.
pub fn rustfmt_or_raw(text: &str) -> String {
    rustfmt(text).unwrap_or_else(|_| text.to_owned())
}
