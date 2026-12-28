//! Writes the version constants of `schema/java/` into `OUT_DIR`, where `version` includes them
//! ([ADR-2643](../../docs/adr/ADR-2643-generated-packet-codecs-are-built.md)).

use std::env;
use std::path::PathBuf;

use anyhow::{Context, Result};

fn main() -> Result<()> {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").context("CARGO_MANIFEST_DIR")?);
    let out = PathBuf::from(env::var_os("OUT_DIR").context("OUT_DIR")?);
    println!("cargo:rerun-if-changed=../../schema/java");
    orewyn_codegen::write_version(&manifest.join("../../schema/java"), &out.join("version.rs"))
}
