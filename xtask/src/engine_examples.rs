//! Builds the example plugins that implement an engine contract, with `cargo loam build`: the
//! plugin workspace builds with plain cargo, which has no bindings for such a contract.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::cargo_loam::deny_warnings;

/// The example crates, as `(directory, package file)`.
const EXAMPLES: &[(&str, &str)] = &[
    ("plugins/example/flat", "loam-example-flat"),
    ("plugins/example/skyport", "loam-example-skyport"),
    ("plugins/example/skyblock", "loam-example-skyblock"),
];

/// Builds each example and writes its package to `out`.
pub fn build(root: &Path, out: &Path) -> Result<()> {
    let status = Command::new(env!("CARGO"))
        .current_dir(root)
        .args(["build", "--quiet", "-p", "cargo-loam"])
        .status()?;
    ensure!(status.success(), "building cargo-loam failed");
    for (dir, name) in EXAMPLES {
        eprintln!("plugin: {name}");
        let target = root.join("plugins/target/engine-examples");
        let status = deny_warnings(&mut Command::new(root.join("target/debug/cargo-loam")))
            .current_dir(root.join(dir))
            .env("CARGO_TARGET_DIR", &target)
            .args(["loam", "build", "--release"])
            .status()
            .context("running cargo loam")?;
        ensure!(status.success(), "cargo loam build failed for {name}");
        let from = target.join("loam").join(format!("{name}.wasm"));
        std::fs::copy(&from, out.join(format!("{}.wasm", name.replace('-', "_"))))
            .with_context(|| format!("copying {}", from.display()))?;
    }
    Ok(())
}
