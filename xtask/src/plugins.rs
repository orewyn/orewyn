//! `cargo xtask plugins`: build the test and example plugins for
//! `wasm32-wasip2` and package the ones that carry a manifest.
//!
//! Each plugin builds alone: the bindings of two worlds cannot be compiled
//! together, and one `cargo build` of the plugin workspace would turn the
//! features of all of them on for all of them.

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

use crate::workspace_root;

/// Builds every plugin of `plugins/` and writes the packages.
pub fn run(_args: &[String]) -> Result<()> {
    let root = workspace_root().join("plugins");
    let manifest = fs::read_to_string(root.join("Cargo.toml"))?;
    let doc: toml::Table = toml::from_str(&manifest)?;
    let members = doc
        .get("workspace")
        .and_then(|w| w.get("members"))
        .and_then(toml::Value::as_array)
        .context("plugins/Cargo.toml has no workspace members")?;
    let out = root.join("target/packages");
    fs::create_dir_all(&out)?;
    for member in members.iter().filter_map(toml::Value::as_str) {
        let dir = root.join(member);
        let name = package_name(&dir)?;
        build(&root, &name)?;
        package(&root, &dir, &name, &out)?;
    }
    eprintln!("plugins built; packages are in {}", out.display());
    Ok(())
}

fn package_name(dir: &Path) -> Result<String> {
    let doc: toml::Table = toml::from_str(&fs::read_to_string(dir.join("Cargo.toml"))?)?;
    doc.get("package")
        .and_then(|p| p.get("name"))
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
        .with_context(|| format!("{} has no package name", dir.display()))
}

fn build(root: &Path, name: &str) -> Result<()> {
    eprintln!("plugin: {name}");
    let status = Command::new(env!("CARGO"))
        .current_dir(root)
        .args([
            "build",
            "--release",
            "--target",
            "wasm32-wasip2",
            "-p",
            name,
        ])
        .status()
        .with_context(|| format!("building {name}"))?;
    ensure!(status.success(), "plugin {name} failed to build");
    Ok(())
}

/// Adds `manifest.toml` as the `loam:manifest` section, when the plugin has one.
fn package(root: &Path, dir: &Path, name: &str, out: &Path) -> Result<()> {
    let file = format!("{}.wasm", name.replace('-', "_"));
    let built = root.join("target/wasm32-wasip2/release").join(&file);
    let wasm = fs::read(&built).with_context(|| format!("reading {}", built.display()))?;
    let manifest = dir.join("manifest.toml");
    if !manifest.exists() {
        return Ok(());
    }
    let text = fs::read_to_string(&manifest)?;
    let packaged = loam_plugin::wasm_with_manifests(&wasm, &text);
    let manifests = loam_plugin::manifests_from_wasm(&packaged)
        .map_err(|e| anyhow::anyhow!("{}: {e}", manifest.display()))?;
    if manifests.is_empty() {
        bail!("{} holds no manifest", manifest.display());
    }
    fs::write(out.join(&file), packaged)?;
    Ok(())
}
