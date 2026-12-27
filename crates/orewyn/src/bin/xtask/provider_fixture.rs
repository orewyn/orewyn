//! Builds `templates/provider` into two components for the integration tests of
//! `orewyn`: `provider_engine.wasm` (contracts and game
//! logic in one plugin) and `provider_caller.wasm` (a plugin that calls its contracts).

use std::path::Path;
use std::process::Command;
use std::thread;

use anyhow::{Context, Result, anyhow, ensure};

use crate::cargo_orewyn::{deny_warnings, lock_like_workspace, nested, target_dir};

/// Copies the template with `cargo orewyn new`, builds it, and writes both packages to `out`.
pub fn build(root: &Path, out: &Path) -> Result<()> {
    eprintln!("plugin: provider template (engine and caller)");
    let work = root.join("target/provider-fixture");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work)?;
    let orewyn = |dir: &Path, target: &Path, args: &[&str]| -> Result<()> {
        let mut command = Command::new(crate::cargo_orewyn::path(root));
        let status = deny_warnings(nested(root, &mut command))
            .env("CARGO_TARGET_DIR", target)
            .current_dir(dir)
            .arg("orewyn")
            .args(args)
            .status()
            .context("running cargo orewyn")?;
        ensure!(status.success(), "cargo orewyn {} failed", args.join(" "));
        Ok(())
    };
    let shared = target_dir(root);
    orewyn(&work, &shared, &["new", "ff", "--template", "provider"])?;
    lock_like_workspace(root, &work.join("ff"))?;
    // Each has other bindings, an input of the SDK. In one target folder cargo would
    // compile the SDK for both again on every run.
    let one = |crate_dir: &str, name: &str, to: &str| -> Result<()> {
        let target = shared.join("with-wit").join(crate_dir);
        orewyn(&work.join("ff").join(crate_dir), &target, &["build"])?;
        // The code only: the tests embed the manifests themselves, so they can change them.
        // `cargo orewyn` compiles a plugin with bindings of its own in this folder.
        let built = target
            .join("orewyn/build")
            .join(name)
            .join("wasm32-wasip2/debug")
            .join(format!("{}.wasm", name.replace('-', "_")));
        std::fs::copy(&built, out.join(to))
            .with_context(|| format!("copying {}", built.display()))?;
        Ok(())
    };
    thread::scope(|scope| {
        let engine = scope.spawn(|| one("engine", "ff", "provider_engine.wasm"));
        one("caller", "ff-caller", "provider_caller.wasm")?;
        engine
            .join()
            .map_err(|_| anyhow!("the build of the provider panicked"))?
    })
}
