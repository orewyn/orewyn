//! Running the checkout's own `cargo orewyn`, for the template, skill and evaluation tasks.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use anyhow::{Context, Result, ensure};

/// Builds `cargo-orewyn` so that [`run`] can start it.
pub fn build(root: &Path) -> Result<()> {
    let status = Command::new(env!("CARGO"))
        .current_dir(root)
        .args(["build", "--quiet", "-p", "orewyn", "--no-default-features"])
        .args(["--features", "cargo-orewyn", "--bin", "cargo-orewyn"])
        .status()?;
    ensure!(status.success(), "building cargo-orewyn failed");
    Ok(())
}

/// Makes any compiler warning fail the plugin build that `command` starts, so
/// that warnings in the SDK or in generated bindings cannot reach a user.
pub fn deny_warnings(command: &mut Command) -> &mut Command {
    command
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env("RUSTFLAGS", "-D warnings")
}

/// The one target folder of every plugin crate that the check builds outside the
/// workspace: templates, first-party plugins, examples of plugins and of skills.
pub fn target_dir(root: &Path) -> PathBuf {
    root.join("target/nested")
}

/// Points the build that `command` starts at [`target_dir`], without debug info
/// and incremental state: nobody debugs these builds, and together they are the
/// largest part of the disk the check needs. Every nested build must use the
/// same settings, or each set of settings compiles the engine once more.
pub fn nested<'a>(root: &Path, command: &'a mut Command) -> &'a mut Command {
    command
        .env("CARGO_TARGET_DIR", target_dir(root))
        .env("CARGO_PROFILE_DEV_DEBUG", "0")
        .env("CARGO_PROFILE_TEST_DEBUG", "0")
        .env("CARGO_INCREMENTAL", "0")
}

/// Gives the crate in `dir` the versions of the workspace's lock file. Cargo
/// drops what the crate does not use and adds what only it uses. Without it a
/// new copy resolves to whatever was released last, and compiles all of it.
pub fn lock_like_workspace(root: &Path, dir: &Path) -> Result<()> {
    fs::copy(root.join("Cargo.lock"), dir.join("Cargo.lock"))
        .with_context(|| format!("copying Cargo.lock to {}", dir.display()))?;
    Ok(())
}

/// `cargo orewyn <args>` in `dir`, as a [`nested`] build.
pub fn run(root: &Path, dir: &Path, args: &[&str]) -> Result<Output> {
    deny_warnings(nested(
        root,
        &mut Command::new(root.join("target/debug/cargo-orewyn")),
    ))
    .current_dir(dir)
    .arg("orewyn")
    .args(args)
    .output()
    .with_context(|| format!("running cargo orewyn {}", args.join(" ")))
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
