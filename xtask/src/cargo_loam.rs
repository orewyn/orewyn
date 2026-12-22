//! Running the checkout's own `cargo loam`, for the template, skill and evaluation tasks.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use anyhow::{Context, Result, ensure};

/// Builds `cargo-loam` so that [`run`] can start it.
pub fn build(root: &Path) -> Result<()> {
    let status = Command::new(env!("CARGO"))
        .current_dir(root)
        .args(["build", "--quiet", "-p", "cargo-loam"])
        .status()?;
    ensure!(status.success(), "building cargo-loam failed");
    Ok(())
}

/// Makes any compiler warning fail the plugin build that `command` starts, so
/// that warnings in the SDK or in generated bindings cannot reach a user.
pub fn deny_warnings(command: &mut Command) -> &mut Command {
    command
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env("RUSTFLAGS", "-D warnings")
}

/// `cargo loam <args>` in `dir`. Every crate shares one target folder, and so the
/// Wasmtime build.
pub fn run(root: &Path, dir: &Path, args: &[&str]) -> Result<Output> {
    deny_warnings(&mut Command::new(root.join("target/debug/cargo-loam")))
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", root.join("target/templates-target"))
        .arg("loam")
        .args(args)
        .output()
        .with_context(|| format!("running cargo loam {}", args.join(" ")))
}

/// What a run printed.
pub fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// Copies the broken example of `templates/tests/wrong-scope` to `to`, with its paths
/// to the SDK pointing at this checkout.
pub fn copy_wrong_scope(root: &Path, to: &Path) -> Result<()> {
    copy_dir(&root.join("templates/tests/wrong-scope"), to)?;
    let manifest = to.join("Cargo.toml");
    let text = fs::read_to_string(&manifest)?;
    let crates = format!("{}/crates/", root.display());
    fs::write(&manifest, text.replace("../../../crates/", &crates))
        .with_context(|| manifest.display().to_string())
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from).with_context(|| from.display().to_string())? {
        let entry = entry?;
        if matches!(entry.file_name().to_str(), Some("target" | "Cargo.lock")) {
            continue;
        }
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}
