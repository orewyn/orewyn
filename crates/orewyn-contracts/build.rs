//! Writes into `OUT_DIR` what follows from `wit/`: the Rust side of every contract, where
//! `contracts::generated` includes it, the list of engine contracts and the list of event files
//! ([ADR-2599](../../docs/adr/ADR-2599-generated-contract-code-is-built.md)).

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use orewyn_witgen::{emit, model};

fn main() -> Result<()> {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").context("CARGO_MANIFEST_DIR")?);
    let out = PathBuf::from(env::var_os("OUT_DIR").context("OUT_DIR")?);
    println!("cargo:rerun-if-changed=../../wit");
    let dir = manifest.join("../../wit");
    let wit = model::load(&dir)?;
    fs::write(out.join("contracts.rs"), emit::module(&wit.contracts))
        .context("writing contracts.rs")?;

    let engine: Vec<&str> = wit
        .contracts
        .iter()
        .filter(|c| c.engine)
        .map(|c| c.id.as_str())
        .collect();
    fs::write(out.join("engine_contracts.rs"), format!("&{engine:?}"))
        .context("writing engine_contracts.rs")?;

    let mut files = Vec::new();
    event_files(&dir, &mut files)?;
    files.sort();
    let mut sidecars = String::from("&[\n");
    for file in files {
        let path = file
            .strip_prefix(&dir)?
            .to_string_lossy()
            .replace('\\', "/");
        let (path, file) = (format!("wit/{path}"), file.to_string_lossy());
        writeln!(sidecars, "({path:?}, include_str!({file:?})),")?;
    }
    sidecars.push(']');
    fs::write(out.join("sidecars.rs"), sidecars).context("writing sidecars.rs")
}

/// Adds every `events.toml` below `dir` to `found`.
fn event_files(dir: &Path, found: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        if path.is_dir() {
            event_files(&path, found)?;
        } else if path.file_name().is_some_and(|n| n == "events.toml") {
            found.push(path);
        }
    }
    Ok(())
}
