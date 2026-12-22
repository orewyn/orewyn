//! Builds `templates/foundation` into two components for the integration tests of
//! `loam-server`: `foundation_engine.wasm` (a foundation and an extension in one
//! plugin) and `foundation_caller.wasm` (an extension that calls its contracts).

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::cargo_loam::deny_warnings;

/// Copies the template with `cargo loam new`, builds it, and writes both packages to `out`.
pub fn build(root: &Path, out: &Path) -> Result<()> {
    eprintln!("plugin: foundation template (engine and caller)");
    let status = Command::new(env!("CARGO"))
        .current_dir(root)
        .args(["build", "--quiet", "-p", "cargo-loam"])
        .status()?;
    ensure!(status.success(), "building cargo-loam failed");
    let work = root.join("target/foundation-fixture");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work)?;
    let target = root.join("target/templates-target");
    let loam = |dir: &Path, args: &[&str]| -> Result<()> {
        let status = deny_warnings(&mut Command::new(root.join("target/debug/cargo-loam")))
            .current_dir(dir)
            .env("CARGO_TARGET_DIR", &target)
            .arg("loam")
            .args(args)
            .status()
            .context("running cargo loam")?;
        ensure!(status.success(), "cargo loam {} failed", args.join(" "));
        Ok(())
    };
    loam(&work, &["new", "ff", "--template", "foundation"])?;
    loam(&work.join("ff"), &["build"])?;
    // The code only: the tests embed the manifests themselves, so they can change them.
    for (from, to) in [
        ("ff.wasm", "foundation_engine.wasm"),
        ("ff_caller.wasm", "foundation_caller.wasm"),
    ] {
        std::fs::copy(target.join("wasm32-wasip2/debug").join(from), out.join(to))
            .with_context(|| format!("copying {from}"))?;
    }
    Ok(())
}
