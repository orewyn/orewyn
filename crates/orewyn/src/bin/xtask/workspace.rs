//! The members of the workspace, read with `cargo metadata`, so that no table
//! of crates has to be kept up to date.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};
use serde_json::Value;

/// One workspace member.
#[derive(Debug, Default)]
pub(crate) struct Member {
    /// The package name.
    pub(crate) name: String,
    /// Its folder, relative to the root, ending in `/`.
    pub(crate) dir: String,
    /// The packages it depends on, of any kind.
    pub(crate) deps: BTreeSet<String>,
    /// Whether it has a library, and so can have doc tests.
    pub(crate) lib: bool,
}

/// Reads the members of the workspace at `root`.
pub(crate) fn members(root: &Path) -> Result<Vec<Member>> {
    let output = Command::new(env!("CARGO"))
        .current_dir(root)
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .output()
        .context("running cargo metadata")?;
    ensure!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    parse(&serde_json::from_slice(&output.stdout)?)
}

fn parse(metadata: &Value) -> Result<Vec<Member>> {
    let root = text(metadata, "workspace_root")?;
    list(metadata, "packages")
        .iter()
        .map(|package| member(package, root))
        .collect()
}

fn member(package: &Value, root: &str) -> Result<Member> {
    let name = text(package, "name")?.to_owned();
    let manifest = Path::new(text(package, "manifest_path")?);
    let dir = manifest
        .parent()
        .and_then(|d| d.strip_prefix(root).ok())
        .with_context(|| format!("{name} lies outside the workspace"))?;
    Ok(Member {
        dir: format!("{}/", dir.display()),
        deps: list(package, "dependencies")
            .iter()
            .filter_map(|d| d.get("name")?.as_str().map(str::to_owned))
            .collect(),
        lib: list(package, "targets").iter().any(|target| {
            list(target, "kind")
                .iter()
                .any(|kind| matches!(kind.as_str(), Some("lib" | "proc-macro")))
        }),
        name,
    })
}

fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    value
        .get(key)
        .and_then(Value::as_str)
        .with_context(|| format!("cargo metadata has no {key}"))
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// What a `git` command in `root` prints.
pub(crate) fn git(root: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git").current_dir(root).args(args).output()?;
    ensure!(output.status.success(), "git {} failed", args.join(" "));
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
