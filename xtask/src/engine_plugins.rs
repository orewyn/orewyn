//! Builds the plugins that implement an engine contract, with `cargo orewyn build`: the
//! plugin workspace builds with plain cargo, which has no bindings for such a contract.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::cargo_orewyn::{deny_warnings, nested, target_dir};

/// The test plugins that implement an engine contract, as `(directory, package file)`.
const FIXTURES: &[(&str, &str)] = &[
    ("test/plugins/flat", "orewyn-test-flat"),
    ("test/plugins/islands", "orewyn-test-islands"),
];

/// Builds each test fixture and writes its package to `out`.
pub fn build(root: &Path, out: &Path) -> Result<()> {
    let status = Command::new(env!("CARGO"))
        .current_dir(root)
        .args(["build", "--quiet", "-p", "cargo-orewyn"])
        .status()?;
    ensure!(status.success(), "building cargo-orewyn failed");
    for (dir, name) in FIXTURES {
        eprintln!("plugin: {name}");
        let mut command = Command::new(root.join("target/debug/cargo-orewyn"));
        let status = deny_warnings(nested(root, &mut command))
            .current_dir(root.join(dir))
            .args(["orewyn", "build", "--release"])
            .status()
            .context("running cargo orewyn")?;
        ensure!(status.success(), "cargo orewyn build failed for {name}");
        let from = target_dir(root).join("orewyn").join(format!("{name}.wasm"));
        std::fs::copy(&from, out.join(format!("{}.wasm", name.replace('-', "_"))))
            .with_context(|| format!("copying {}", from.display()))?;
    }
    Ok(())
}
