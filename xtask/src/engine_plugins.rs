//! Builds the plugins that implement an engine contract, with `cargo loam build`: the
//! plugin workspace builds with plain cargo, which has no bindings for such a contract.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::cargo_loam::{deny_warnings, nested, target_dir};

/// The test plugins that implement an engine contract, as `(directory, package file)`.
const FIXTURES: &[(&str, &str)] = &[
    ("plugins/test/flat", "loam-test-flat"),
    ("plugins/test/islands", "loam-test-islands"),
];

/// The first-party plugins that an integration test of `loam-server` runs, in the same form.
const FIRST_PARTY: &[(&str, &str)] = &[("plugins/anticheat/movement", "loam-anticheat-movement")];

/// Builds each test fixture and first-party plugin and writes its package to `out`.
pub fn build(root: &Path, out: &Path) -> Result<()> {
    let status = Command::new(env!("CARGO"))
        .current_dir(root)
        .args(["build", "--quiet", "-p", "cargo-loam"])
        .status()?;
    ensure!(status.success(), "building cargo-loam failed");
    for (dir, name) in FIXTURES.iter().chain(FIRST_PARTY) {
        eprintln!("plugin: {name}");
        let mut command = Command::new(root.join("target/debug/cargo-loam"));
        let status = deny_warnings(nested(root, &mut command))
            .current_dir(root.join(dir))
            .args(["loam", "build", "--release"])
            .status()
            .context("running cargo loam")?;
        ensure!(status.success(), "cargo loam build failed for {name}");
        let from = target_dir(root).join("loam").join(format!("{name}.wasm"));
        std::fs::copy(&from, out.join(format!("{}.wasm", name.replace('-', "_"))))
            .with_context(|| format!("copying {}", from.display()))?;
    }
    Ok(())
}
