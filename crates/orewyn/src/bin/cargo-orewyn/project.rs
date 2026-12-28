//! Finds the plugin crates: the packages that have an `orewyn.toml`.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::run;

/// One plugin crate.
pub struct Crate {
    /// The package name.
    pub name: String,
    /// The folder of its `Cargo.toml`.
    pub dir: PathBuf,
    /// The target directory of its workspace.
    pub target: PathBuf,
    /// The folder of the platform's WIT (next to the SDK that the crate uses).
    pub platform_wit: Option<PathBuf>,
    /// Extra WIT folders from `[package.metadata.orewyn] wit`.
    pub wit: Vec<PathBuf>,
    /// Whether it uses the SDK with the `stateful-world-plugin` feature.
    pub stateful: bool,
}

/// The checkout of orewyn that built this binary.
pub fn own_checkout() -> PathBuf {
    let krate = Path::new(env!("CARGO_MANIFEST_DIR"));
    // Without `..`, because `cargo orewyn new` writes this path into the new crate.
    krate.ancestors().nth(2).unwrap_or(krate).to_path_buf()
}

/// What `cargo metadata` says about the workspace of `dir`.
pub fn metadata(dir: &Path) -> Result<Value> {
    let out = run::command()
        .current_dir(dir)
        .args(["metadata", "--format-version", "1"])
        .output()
        .context("running cargo metadata")?;
    if !out.status.success() {
        bail!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

/// Whether a package asks `orewyn-sdk` for the world with save and restore hooks.
fn stateful(package: &Value) -> bool {
    package["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["name"] == "orewyn-sdk")
        .filter_map(|d| d["features"].as_array())
        .flatten()
        .any(|f| f == "stateful-world-plugin")
}

/// The plugin crates under `dir`: the crate of `dir` itself, or every
/// crate of the workspace when `dir` holds none.
pub fn find(dir: &Path) -> Result<Vec<Crate>> {
    let meta = metadata(dir)?;
    let target = PathBuf::from(meta["target_directory"].as_str().unwrap_or("target"));
    let members: Vec<&str> = meta["workspace_members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let packages = meta["packages"].as_array().cloned().unwrap_or_default();
    let platform_wit = packages
        .iter()
        .find(|p| p["name"] == "orewyn-sdk")
        .and_then(|p| p["manifest_path"].as_str())
        .and_then(|m| {
            Path::new(m)
                .parent()?
                .parent()?
                .parent()
                .map(|r| r.join("wit"))
        })
        .filter(|w| w.exists());
    let mut all = Vec::new();
    for p in &packages {
        if !members.contains(&p["id"].as_str().unwrap_or_default()) {
            continue;
        }
        let pdir = Path::new(p["manifest_path"].as_str().unwrap_or_default())
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        if !pdir.join("orewyn.toml").exists() {
            continue;
        }
        let wit = p["metadata"]["orewyn"]["wit"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|w| pdir.join(w))
            .collect();
        all.push(Crate {
            name: p["name"].as_str().unwrap_or_default().to_owned(),
            dir: pdir,
            target: target.clone(),
            platform_wit: platform_wit.clone(),
            wit,
            stateful: stateful(p),
        });
    }
    let here = dir.canonicalize()?;
    if let Some(own) = all
        .iter()
        .position(|c| c.dir.canonicalize().ok() == Some(here.clone()))
    {
        return Ok(vec![all.swap_remove(own)]);
    }
    if all.is_empty() {
        bail!("no orewyn.toml found in {} or its workspace", dir.display());
    }
    Ok(all)
}
