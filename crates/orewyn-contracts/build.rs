//! Writes the Rust side of every contract in `wit/` into `OUT_DIR`, where
//! `contracts::generated` includes it
//! ([ADR-2599](../../docs/adr/ADR-2599-generated-contract-code-is-built.md)).

use std::env;
use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use orewyn_witgen::{emit, model};

fn main() -> Result<()> {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").context("CARGO_MANIFEST_DIR")?);
    let out = PathBuf::from(env::var_os("OUT_DIR").context("OUT_DIR")?);
    println!("cargo:rerun-if-changed=../../wit");
    let wit = model::load(&manifest.join("../../wit"))?;
    fs::write(out.join("contracts.rs"), emit::module(&wit.contracts))
        .context("writing contracts.rs")
}
