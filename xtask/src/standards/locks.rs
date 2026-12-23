//! The lock files of the plugin crates outside the workspace use the
//! workspace's versions.
//!
//! The check builds them all into one target folder. A crate that they lock to
//! another version than the workspace does is compiled again, and so is all
//! that depends on it, the engine included
//! ([ADR 0282](../../../docs/adr/0282-the-check-runs-its-tests-with-nextest.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};
use toml::Value;

use super::lints::read;

/// The folders that hold the plugin crates.
const ROOTS: [&str; 2] = ["plugins", "skills"];

/// Registry package name to the versions that a lock file holds.
type Versions = BTreeMap<String, BTreeSet<String>>;

pub fn check(root: &Path, problems: &mut Vec<String>) -> Result<()> {
    let workspace = versions(&root.join("Cargo.lock"))?;
    for lock in lock_files(root)? {
        let drifted = drift(&workspace, &versions(&lock)?);
        if !drifted.is_empty() {
            let name = lock.strip_prefix(root).unwrap_or(&lock).display();
            problems.push(format!(
                "{name} locks other versions than Cargo.lock ({}); run `cargo xtask sync-locks`",
                drifted.join(", ")
            ));
        }
    }
    Ok(())
}

/// `cargo xtask sync-locks`: resolves each of those lock files again, starting
/// from the workspace's.
pub fn sync(root: &Path) -> Result<()> {
    for lock in lock_files(root)? {
        let dir = lock.parent().context("a lock file without a folder")?;
        fs::copy(root.join("Cargo.lock"), &lock)?;
        eprintln!("{}", lock.display());
        // `metadata` prunes and completes the lock file without building.
        let status = Command::new(env!("CARGO"))
            .current_dir(dir)
            .args(["metadata", "--format-version", "1"])
            .stdout(std::process::Stdio::null())
            .status()
            .context("running cargo metadata")?;
        ensure!(
            status.success(),
            "cargo metadata failed in {}",
            dir.display()
        );
    }
    Ok(())
}

/// One entry for each package that `other` holds in a version the workspace
/// does not, when the workspace has the package at all.
fn drift(workspace: &Versions, other: &Versions) -> Vec<String> {
    let mut out = Vec::new();
    for (name, versions) in other {
        if let Some(known) = workspace.get(name) {
            for version in versions.difference(known) {
                out.push(format!("{name} {version}"));
            }
        }
    }
    out
}

/// The registry packages of a lock file.
fn versions(lock: &Path) -> Result<Versions> {
    let doc = read(lock)?;
    let mut out = Versions::new();
    let packages = doc.get("package").and_then(Value::as_array);
    for package in packages.into_iter().flatten() {
        let text = |key: &str| package.get(key).and_then(Value::as_str);
        if let (Some(name), Some(version), Some(_)) =
            (text("name"), text("version"), text("source"))
        {
            out.entry(name.to_owned())
                .or_default()
                .insert(version.to_owned());
        }
    }
    Ok(out)
}

fn lock_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut folders: Vec<PathBuf> = ROOTS.iter().map(|r| root.join(r)).collect();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).with_context(|| folder.display().to_string())? {
            let entry = entry?;
            let name = entry.file_name();
            if entry.file_type()?.is_dir() && name != "target" {
                folders.push(entry.path());
            } else if name == "Cargo.lock" {
                out.push(entry.path());
            }
        }
    }
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(pairs: &[(&str, &str)]) -> Versions {
        let mut out = Versions::new();
        for (name, version) in pairs {
            out.entry((*name).to_owned())
                .or_default()
                .insert((*version).to_owned());
        }
        out
    }

    #[test]
    fn only_another_version_of_a_shared_package_drifts() {
        let workspace = of(&[("tokio", "1.0.0"), ("rand", "0.8.0"), ("rand", "0.9.0")]);
        let other = of(&[("tokio", "1.1.0"), ("rand", "0.8.0"), ("serde", "1.0.0")]);
        assert_eq!(drift(&workspace, &other), ["tokio 1.1.0"]);
    }
}
