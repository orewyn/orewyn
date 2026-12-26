//! The agent skills in a plugin crate: `cargo orewyn new` installs them and
//! `cargo orewyn skills` updates them
//! ([ADR-0078](../../../docs/adr/ADR-0078-installing-skills-with-cargo-orewyn-new.md)).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::Value;

/// The skill for work on orewyn itself; plugin authors do not get it.
const MAINTAIN: &str = "orewyn-skills-maintain";
/// The folders that hold one link for each skill.
const LINK_DIRS: [&str; 2] = [".claude/skills", ".agent/skills"];
/// Where orewyn's docs are, for the links of the installed copies.
const DOCS_URL: &str = "https://github.com/orewyn/orewyn/blob";

/// The names of the skills that a plugin author gets, from `skills/` of a checkout.
fn names(checkout: &Path) -> Result<Vec<String>> {
    let mut out: Vec<String> = fs::read_dir(checkout.join("skills"))
        .with_context(|| format!("{} has no skills/ folder", checkout.display()))?
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("orewyn-") && n != MAINTAIN)
        .collect();
    out.sort();
    Ok(out)
}

/// Copies the skills into `crate_dir`, with their links and `skills/.orewyn-rev`.
/// Returns the names of the skills whose text changed.
pub fn install(checkout: &Path, crate_dir: &Path, rev: &str) -> Result<Vec<String>> {
    let mut changed = Vec::new();
    for name in names(checkout)? {
        let to = crate_dir.join("skills").join(&name);
        let before = fs::read_to_string(to.join("SKILL.md")).unwrap_or_default();
        let _ = fs::remove_dir_all(&to);
        copy(&checkout.join("skills").join(&name), &to, rev)?;
        if fs::read_to_string(to.join("SKILL.md")).unwrap_or_default() != before {
            changed.push(name.clone());
        }
        for dir in LINK_DIRS {
            link(&crate_dir.join(dir), &name)?;
        }
    }
    fs::write(crate_dir.join("skills/.orewyn-rev"), format!("{rev}\n"))?;
    Ok(changed)
}

/// `SKILL.md` and `reference/`; the example and the sources are for orewyn's own checks.
fn copy(from: &Path, to: &Path, rev: &str) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if path.is_dir() && name == "reference" {
            copy(&path, &to.join(&name), rev)?;
        } else if path.extension().is_some_and(|e| e == "md") {
            fs::write(to.join(&name), pin_links(&fs::read_to_string(&path)?, rev))?;
        }
    }
    Ok(())
}

/// Rewrites `](../../docs/...)` and the like to a link at the pinned revision.
pub fn pin_links(text: &str, rev: &str) -> String {
    let mut out = text.to_owned();
    for prefix in ["../../../docs/", "../../docs/", "../docs/"] {
        out = out.replace(&format!("]({prefix}"), &format!("]({DOCS_URL}/{rev}/docs/"));
    }
    out
}

fn link(dir: &Path, name: &str) -> Result<()> {
    fs::create_dir_all(dir)?;
    let at = dir.join(name);
    let _ = fs::remove_file(&at);
    #[cfg(unix)]
    std::os::unix::fs::symlink(format!("../../skills/{name}"), &at)?;
    #[cfg(not(unix))]
    copy(&dir.join("../../skills").join(name), &at, "")?;
    Ok(())
}

/// The checkout of orewyn that the crate's `orewyn-sdk` comes from, and its revision.
pub fn sdk(dir: &Path) -> Result<(PathBuf, String)> {
    let out = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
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
    let meta: Value = serde_json::from_slice(&out.stdout)?;
    let sdk = meta["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["name"] == "orewyn-sdk")
        .context("this crate does not depend on orewyn-sdk")?;
    let manifest = Path::new(sdk["manifest_path"].as_str().unwrap_or_default());
    let checkout = manifest
        .ancestors()
        .nth(3)
        .context("the checkout of orewyn")?
        .to_path_buf();
    // A git dependency names its commit after `#`; a path dependency is the checkout's HEAD.
    let rev = sdk["source"]
        .as_str()
        .and_then(|s| s.split('#').nth(1))
        .map_or_else(|| head(&checkout), str::to_owned);
    Ok((checkout, rev))
}

fn head(checkout: &Path) -> String {
    Command::new("git")
        .current_dir(checkout)
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map_or_else(
            || "main".to_owned(),
            |o| String::from_utf8_lossy(&o.stdout).trim().to_owned(),
        )
}

/// The revision of a checkout, for `cargo orewyn new`.
pub fn rev_of(checkout: &Path) -> String {
    head(checkout)
}

/// `cargo orewyn skills`: updates the installed skills to the SDK's revision.
pub fn run(_args: &[String]) -> Result<()> {
    let here = std::env::current_dir()?;
    let (checkout, rev) = sdk(&here)?;
    let root = root_of(&here);
    let changed = install(&checkout, &root, &rev)?;
    if changed.is_empty() {
        eprintln!("the skills are current (rev {rev})");
    } else {
        eprintln!("updated at rev {rev}: {}", changed.join(", "));
    }
    Ok(())
}

/// The folder that holds `skills/`: the crate or workspace root.
fn root_of(dir: &Path) -> PathBuf {
    dir.ancestors()
        .find(|d| d.join("skills/.orewyn-rev").exists())
        .unwrap_or(dir)
        .to_path_buf()
}

/// A warning when the installed skills are for another revision than the SDK's.
pub fn warn_if_stale(dir: &Path) {
    let root = root_of(dir);
    let Ok(installed) = fs::read_to_string(root.join("skills/.orewyn-rev")) else {
        return;
    };
    let Ok((_, rev)) = sdk(dir) else { return };
    if installed.trim() != rev {
        eprintln!(
            "warning: the skills in skills/ are for rev {}, but the SDK is at rev {rev}; run `cargo orewyn skills`",
            installed.trim()
        );
    }
}

#[cfg(test)]
mod tests;
