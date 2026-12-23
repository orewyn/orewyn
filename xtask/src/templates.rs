//! `cargo xtask templates`: every template builds and passes `cargo orewyn test`
//! after `cargo orewyn new`, the broken example fails the way it should
//! ([ADR 0092](../../docs/adr/0092-templates.md)), the first-party SDK
//! plugins pass clippy and `cargo orewyn test` in place, and the example plugins
//! with their own bindings pass `cargo orewyn test`.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

use crate::{cargo_orewyn, workspace_root};

/// The templates that `cargo orewyn new` offers.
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
    cargo_orewyn::build(&root)?;
    for template in TEMPLATES {
        if !root.join("templates").join(template).exists() {
            continue;
        }
        eprintln!("check: template {template}: new, build, test");
        let name = format!("t-{template}");
        let out = cargo_orewyn::run(&root, &work, &["new", &name, "--template", template])?;
        ensure!(
            out.status.success(),
            "cargo orewyn new {template} failed:\n{}",
            cargo_orewyn::text(&out)
        );
        cargo_orewyn::lock_like_workspace(&root, &work.join(&name))?;
        let out = cargo_orewyn::run(&root, &work.join(&name), &["test"])?;
        ensure!(
            out.status.success(),
            "template {template} does not pass its tests:\n{}",
            cargo_orewyn::text(&out)
        );
    }
    wrong_scope(&root, &work)?;
    sdk_plugins(&root)?;
    crate::engine_examples::test(&root)
}

/// Each first-party SDK plugin passes clippy and its tests where it lives.
fn sdk_plugins(root: &Path) -> Result<()> {
    for plugin in SDK_PLUGINS {
        let dir = root.join(plugin);
        eprintln!("check: plugin {plugin}: clippy, build, test");
        // Its lock file is not committed, so give it the workspace's versions.
        cargo_orewyn::lock_like_workspace(root, &dir)?;
        let out = cargo_orewyn::nested(root, &mut Command::new(env!("CARGO")))
            .current_dir(&dir)
            .args(["clippy", "--quiet", "--all-targets", "--", "-D", "warnings"])
            .output()
            .context("cargo clippy")?;
        ensure!(
            out.status.success(),
            "{plugin} fails clippy:\n{}",
            cargo_orewyn::text(&out)
        );
        let out = cargo_orewyn::run(root, &dir, &["test"])?;
        ensure!(
            out.status.success(),
            "{plugin} does not pass its tests:\n{}",
            cargo_orewyn::text(&out)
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
    cargo_orewyn::copy_wrong_scope(root, &to)?;
    cargo_orewyn::lock_like_workspace(root, &to)?;
    let out = cargo_orewyn::run(root, &to, &["test"])?;
    let all = cargo_orewyn::text(&out);
    if out.status.success() {
        bail!("the wrong-scope example passed; the scope comparison does not work");
    }
    ensure!(
        all.contains("the declaration is wrong"),
        "wrong-scope failed, but not with the expected message:\n{all}"
    );
    Ok(())
}
