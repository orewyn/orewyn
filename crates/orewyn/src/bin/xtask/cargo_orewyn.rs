//! Running the checkout's own `cargo orewyn`, for the example, skill and evaluation tasks.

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
    fs::create_dir_all(target_dir(root))?;
    fs::copy(root.join("target/debug/cargo-orewyn"), path(root)).context("copying cargo-orewyn")?;
    Ok(())
}

/// The `cargo orewyn` that [`build`] made. It is a copy: a build of the workspace
/// beside this one puts its own in place of `target/debug/cargo-orewyn`.
pub fn path(root: &Path) -> PathBuf {
    target_dir(root).join("cargo-orewyn")
}

/// Makes any compiler warning fail the plugin build that `command` starts, so
/// that warnings in the SDK or in generated bindings cannot reach a user.
pub fn deny_warnings(command: &mut Command) -> &mut Command {
    command
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env("RUSTFLAGS", "-D warnings")
}

/// The one target folder of every plugin crate that the check builds outside the
/// workspace: example plugins, first-party plugins, examples of plugins and of skills.
pub fn target_dir(root: &Path) -> PathBuf {
    root.join("target/nested")
}

/// Points the build that `command` starts at [`target_dir`], without debug info
/// and incremental state: nobody debugs these builds, and together they are the
/// largest part of the disk the check needs. Every nested build must use the
/// same settings, or each set of settings compiles the engine once more. A
/// `CARGO_INCREMENTAL` of the caller stays: a fresh runner keeps the state on purpose.
pub fn nested<'a>(root: &Path, command: &'a mut Command) -> &'a mut Command {
    let incremental = std::env::var_os("CARGO_INCREMENTAL").unwrap_or_else(|| "0".into());
    command
        .env("CARGO_TARGET_DIR", target_dir(root))
        .env("CARGO_PROFILE_DEV_DEBUG", "0")
        .env("CARGO_PROFILE_TEST_DEBUG", "0")
        .env("CARGO_INCREMENTAL", incremental)
}

/// Gives the crate in `dir` the versions of the workspace's lock file. Cargo
/// drops what the crate does not use and adds what only it uses. Without it a
/// new copy resolves to whatever was released last, and compiles all of it.
pub fn lock_like_workspace(root: &Path, dir: &Path) -> Result<()> {
    fs::copy(root.join("Cargo.lock"), dir.join("Cargo.lock"))
        .with_context(|| format!("copying Cargo.lock to {}", dir.display()))?;
    Ok(())
}

/// Copies the crate in `from` to `to`, without what a build left there.
pub fn copy_crate(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to).with_context(|| format!("creating {}", to.display()))?;
    for entry in fs::read_dir(from).with_context(|| format!("reading {}", from.display()))? {
        let entry = entry?;
        let (path, target) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            if entry.file_name() != "target" {
                copy_crate(&path, &target)?;
            }
        } else {
            fs::copy(&path, &target).with_context(|| format!("copying {}", path.display()))?;
        }
    }
    Ok(())
}

/// `cargo orewyn <args>` in `dir`, as a [`nested`] build.
pub fn run(root: &Path, dir: &Path, args: &[&str]) -> Result<Output> {
    deny_warnings(nested(root, &mut Command::new(path(root))))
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
