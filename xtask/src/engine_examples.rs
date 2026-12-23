//! Builds the example plugins that implement an engine contract, with `cargo orewyn build`: the
//! plugin workspace builds with plain cargo, which has no bindings for such a contract.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::cargo_orewyn::{deny_warnings, nested, target_dir};

/// The example crates, as `(directory, package file)`.
const EXAMPLES: &[(&str, &str)] = &[
    ("plugins/example/flat", "orewyn-example-flat"),
    ("plugins/example/mob-arena", "orewyn-example-mob-arena"),
    ("plugins/example/bedwars", "orewyn-example-bedwars"),
    ("plugins/example/lobby", "orewyn-example-lobby"),
    ("plugins/example/skyblock", "orewyn-example-skyblock"),
];

/// The first-party plugins that an integration test of `orewyn` runs, in the same form.
const FIRST_PARTY: &[(&str, &str)] = &[("plugins/anticheat/movement", "orewyn-anticheat-movement")];

/// Runs `cargo orewyn test` in each example that has a `tests` directory. The `cargo-orewyn`
/// binary and the extracted vanilla data must be there.
pub fn test(root: &Path) -> Result<()> {
    for (dir, name) in EXAMPLES {
        if !root.join(dir).join("tests").is_dir() {
            continue;
        }
        eprintln!("check: example {name}: test");
        let mut command = Command::new(root.join("target/debug/cargo-orewyn"));
        let status = deny_warnings(nested(root, &mut command))
            .current_dir(root.join(dir))
            .args(["orewyn", "test"])
            .status()
            .context("running cargo orewyn")?;
        ensure!(status.success(), "cargo orewyn test failed for {name}");
    }
    Ok(())
}

/// Builds each example and first-party plugin and writes its package to `out`.
pub fn build(root: &Path, out: &Path) -> Result<()> {
    let status = Command::new(env!("CARGO"))
        .current_dir(root)
        .args(["build", "--quiet", "-p", "cargo-orewyn"])
        .status()?;
    ensure!(status.success(), "building cargo-orewyn failed");
    for (dir, name) in EXAMPLES.iter().chain(FIRST_PARTY) {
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
