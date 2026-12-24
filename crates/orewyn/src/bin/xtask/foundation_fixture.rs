//! Builds `templates/foundation` into two components for the integration tests of
//! `orewyn`: `foundation_engine.wasm` (a foundation and an extension in one
//! plugin) and `foundation_caller.wasm` (an extension that calls its contracts).

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::cargo_orewyn::{deny_warnings, lock_like_workspace, nested, target_dir};

/// Copies the template with `cargo orewyn new`, builds it, and writes both packages to `out`.
pub fn build(root: &Path, out: &Path) -> Result<()> {
    eprintln!("plugin: foundation template (engine and caller)");
    let status = Command::new(env!("CARGO"))
        .current_dir(root)
        .args(["build", "--quiet", "-p", "cargo-orewyn"])
        .status()?;
    ensure!(status.success(), "building cargo-orewyn failed");
    let work = root.join("target/foundation-fixture");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work)?;
    let target = target_dir(root);
    let orewyn = |dir: &Path, args: &[&str]| -> Result<()> {
        let mut command = Command::new(root.join("target/debug/cargo-orewyn"));
        let status = deny_warnings(nested(root, &mut command))
            .current_dir(dir)
            .arg("orewyn")
            .args(args)
            .status()
            .context("running cargo orewyn")?;
        ensure!(status.success(), "cargo orewyn {} failed", args.join(" "));
        Ok(())
    };
    orewyn(&work, &["new", "ff", "--template", "foundation"])?;
    lock_like_workspace(root, &work.join("ff"))?;
    orewyn(&work.join("ff"), &["build"])?;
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
