//! `cargo xtask templates`: every template builds and passes `cargo loam test`
//! after `cargo loam new`, the broken example fails the way it should
//! ([ADR 0092](../../docs/adr/0092-templates.md)), and the first-party SDK
//! plugins pass clippy and `cargo loam test` in place.

use std::path::Path;
use std::process::{Command, Output};

use anyhow::{Context, Result, bail, ensure};

use crate::workspace_root;

/// The templates that `cargo loam new` offers.
const TEMPLATES: [&str; 4] = ["extension", "contract", "scoped", "foundation"];
/// The first-party plugins built on the SDK, each its own crate.
pub const SDK_PLUGINS: [&str; 3] = [
    "plugins/anticheat/gate",
    "plugins/anticheat/client",
    "plugins/anticheat/movement",
];

pub fn run() -> Result<()> {
    let root = workspace_root();
    let work = root.join("target/templates");
    // The shared target folder stays between runs; only the copies are new.
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work)?;
    let status = Command::new(env!("CARGO"))
        .current_dir(&root)
        .args(["build", "--quiet", "-p", "cargo-loam"])
        .status()?;
    ensure!(status.success(), "building cargo-loam failed");
    for template in TEMPLATES {
        if !root.join("templates").join(template).exists() {
            continue;
        }
        eprintln!("check: template {template}: new, build, test");
        let name = format!("t-{template}");
        let out = loam(&root, &work, &["new", &name, "--template", template])?;
        ensure!(
            out.status.success(),
            "cargo loam new {template} failed:\n{}",
            text(&out)
        );
        let out = loam(&root, &work.join(&name), &["test"])?;
        ensure!(
            out.status.success(),
            "template {template} does not pass its tests:\n{}",
            text(&out)
        );
    }
    wrong_scope(&root, &work)?;
    sdk_plugins(&root)
}

/// Each first-party SDK plugin passes clippy and its tests where it lives.
fn sdk_plugins(root: &Path) -> Result<()> {
    for plugin in SDK_PLUGINS {
        let dir = root.join(plugin);
        eprintln!("check: plugin {plugin}: clippy, build, test");
        let out = Command::new(env!("CARGO"))
            .current_dir(&dir)
            .env("CARGO_TARGET_DIR", root.join("target/templates-target"))
            .args(["clippy", "--quiet", "--all-targets", "--", "-D", "warnings"])
            .output()
            .context("cargo clippy")?;
        ensure!(
            out.status.success(),
            "{plugin} fails clippy:\n{}",
            text(&out)
        );
        let out = loam(root, &dir, &["test"])?;
        ensure!(
            out.status.success(),
            "{plugin} does not pass its tests:\n{}",
            text(&out)
        );
    }
    Ok(())
}

/// The broken example must fail, and the message must say the declaration is wrong.
fn wrong_scope(root: &Path, work: &Path) -> Result<()> {
    let from = root.join("templates/tests/wrong-scope");
    if !from.exists() {
        return Ok(());
    }
    eprintln!("check: template wrong-scope fails with \"the declaration is wrong\"");
    let to = work.join("wrong-scope");
    Command::new("cp")
        .arg("-r")
        .arg(&from)
        .arg(&to)
        .status()
        .context("cp")?;
    let manifest = to.join("Cargo.toml");
    let text_in = std::fs::read_to_string(&manifest)?;
    let crates = format!("{}/crates/", root.display());
    std::fs::write(&manifest, text_in.replace("../../../crates/", &crates))?;
    let out = loam(root, &to, &["test"])?;
    let all = text(&out);
    if out.status.success() {
        bail!("the wrong-scope example passed; the scope comparison does not work");
    }
    ensure!(
        all.contains("the declaration is wrong"),
        "wrong-scope failed, but not with the expected message:\n{all}"
    );
    Ok(())
}

fn loam(root: &Path, dir: &Path, args: &[&str]) -> Result<Output> {
    let exe = root.join("target/debug/cargo-loam");
    Command::new(exe)
        .current_dir(dir)
        // One target folder for every template: they share the wasmtime build.
        .env("CARGO_TARGET_DIR", root.join("target/templates-target"))
        .arg("loam")
        .args(args)
        .output()
        .with_context(|| format!("running cargo loam {}", args.join(" ")))
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}
