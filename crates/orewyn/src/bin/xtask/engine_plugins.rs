//! Builds the plugins that implement an engine contract, with `cargo orewyn build`: the
//! plugin workspace builds with plain cargo, which has no bindings for such a contract.

use std::path::Path;
use std::process::Command;
use std::thread;

use anyhow::{Context, Result, anyhow, ensure};

use crate::cargo_orewyn::{nested, target_dir, with_bindings};

/// The test plugins that implement an engine contract, as `(directory, package file)`.
const FIXTURES: &[(&str, &str)] = &[
    ("test/plugins/faulty", "orewyn-test-faulty"),
    ("test/plugins/flat", "orewyn-test-flat"),
    ("test/plugins/herd", "orewyn-test-herd"),
    ("test/plugins/stock", "orewyn-test-stock"),
    ("test/plugins/islands", "orewyn-test-islands"),
    ("test/plugins/landmarks", "orewyn-test-landmarks"),
    ("test/plugins/spill", "orewyn-test-spill"),
];

/// Builds the test fixtures and writes their packages to `out`.
pub fn build(root: &Path, out: &Path) -> Result<()> {
    thread::scope(|scope| {
        let mut builds = Vec::new();
        for (dir, name) in FIXTURES {
            builds.push(scope.spawn(move || fixture(root, out, dir, name)));
        }
        for build in builds {
            build
                .join()
                .map_err(|_| anyhow!("the build of a fixture panicked"))??;
        }
        Ok(())
    })
}

fn fixture(root: &Path, out: &Path, dir: &str, name: &str) -> Result<()> {
    eprintln!("plugin: {name}");
    let mut command = Command::new(crate::cargo_orewyn::path(root));
    let target = target_dir(root).join("packages").join(name);
    let status = with_bindings(root, nested(root, &mut command))
        .env("CARGO_TARGET_DIR", &target)
        .current_dir(root.join(dir))
        .args(["orewyn", "build", "--release"])
        .status()
        .context("running cargo orewyn")?;
    ensure!(status.success(), "cargo orewyn build failed for {name}");
    let from = target.join("orewyn").join(format!("{name}.wasm"));
    std::fs::copy(&from, out.join(format!("{}.wasm", name.replace('-', "_"))))
        .with_context(|| format!("copying {}", from.display()))?;
    Ok(())
}
