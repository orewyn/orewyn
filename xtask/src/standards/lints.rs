//! Every crate of the workspace is held to the same lints.
//!
//! A member inherits `[workspace.lints]`. `orewyn-guest` and `orewyn-sdk` cannot,
//! because their generated bindings contain unsafe code, so the table of each
//! must equal the workspace's apart from the lints named in [`OWN_TABLES`]. The
//! first-party SDK plugins build outside the workspace, so they state it too. A
//! crate with its own `clippy.toml` replaces the root file, so it must repeat
//! every line of it.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use toml::{Table, Value};

use super::read;
use crate::templates::SDK_PLUGINS;
use crate::workspace::Member;

/// The members that state their lints themselves, each with the `rust` lints
/// in which it may differ from the workspace.
const OWN_TABLES: [(&str, &[&str]); 2] = [
    ("orewyn-guest", &["unsafe_code"]),
    ("orewyn-sdk", &["unsafe_code", "unexpected_cfgs"]),
];

/// What is wrong with the `[lints]` of one member, if anything.
pub(super) fn problem(member: &str, manifest: &Table) -> Option<String> {
    let inherits = manifest
        .get("lints")
        .and_then(|l| l.get("workspace"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    (!inherits).then(|| format!("{member}: add `[lints]` with `workspace = true`"))
}

/// The problems of the members that state their own table, and of the SDK
/// plugins, which build outside the workspace.
pub(super) fn own_tables(
    root: &Path,
    members: &[Member],
    problems: &mut Vec<String>,
) -> Result<()> {
    let workspace = read(&root.join("Cargo.toml"))?;
    let shared = workspace
        .get("workspace")
        .and_then(|w| w.get("lints"))
        .and_then(Value::as_table)
        .context("the root Cargo.toml has no [workspace.lints]")?;
    for (name, differ) in OWN_TABLES {
        if let Some(member) = members.iter().find(|m| m.name == name) {
            let manifest = read(&root.join(&member.dir).join("Cargo.toml"))?;
            problems.extend(table_problem(&member.dir, &manifest, shared, differ));
        }
    }
    for plugin in SDK_PLUGINS {
        let dir = format!("{plugin}/");
        let manifest = read(&root.join(&dir).join("Cargo.toml"))?;
        problems.extend(table_problem(&dir, &manifest, shared, &[]));
        check_clippy_file(root, &dir, problems)?;
    }
    Ok(())
}

/// Whether `member` states its lints itself.
pub(super) fn has_own_table(member: &str) -> bool {
    OWN_TABLES.iter().any(|(name, _)| *name == member)
}

/// What is wrong with a table that must equal the workspace's.
fn table_problem(dir: &str, manifest: &Table, shared: &Table, differ: &[&str]) -> Option<String> {
    let without = |table: Option<&Table>| {
        let mut table = table.cloned().unwrap_or_default();
        if let Some(Value::Table(rust)) = table.get_mut("rust") {
            rust.retain(|name, _| !differ.contains(&name));
        }
        table
    };
    let lints = manifest.get("lints").and_then(Value::as_table);
    (without(lints) != without(Some(shared))).then(|| {
        format!(
            "{dir}Cargo.toml: [lints] must equal [workspace.lints], apart from these: {differ:?}"
        )
    })
}

/// Adds the lines of the root `clippy.toml` that the member's own file leaves
/// out.
pub(super) fn check_clippy_file(root: &Path, dir: &str, problems: &mut Vec<String>) -> Result<()> {
    let own = root.join(dir).join("clippy.toml");
    if !own.exists() {
        return Ok(());
    }
    let shared = fs::read_to_string(root.join("clippy.toml"))?;
    problems.extend(missing_lines(dir, &shared, &fs::read_to_string(own)?));
    Ok(())
}

fn missing_lines(dir: &str, shared: &str, own: &str) -> Vec<String> {
    shared
        .lines()
        .filter(|line| !line.trim().is_empty() && !own.lines().any(|l| l == *line))
        .map(|line| format!("{dir}clippy.toml: repeat this line of the root file: {line}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(text: &str) -> Table {
        toml::from_str(text).unwrap()
    }

    #[test]
    fn a_member_must_inherit_the_workspace_lints() {
        assert_eq!(problem("a", &table("[lints]\nworkspace = true")), None);
        assert!(problem("a", &table("[package]\nname = \"a\"")).is_some());
        assert!(problem("a", &table("[lints.rust]\nunsafe_code = \"allow\"")).is_some());
    }

    #[test]
    fn a_crate_clippy_file_repeats_the_root() {
        let shared = "a = 1\nb = [\n  2,\n]\n";
        assert!(missing_lines("crates/a/", shared, "a = 1\nb = [\n  2,\n]\nc = 3\n").is_empty());
        assert_eq!(
            missing_lines("crates/a/", shared, "b = [\n  2,\n]\n").len(),
            1
        );
    }

    #[test]
    fn the_guest_table_equals_the_workspace_without_unsafe_code() {
        let shared = table(
            "[rust]\nunsafe_code = \"forbid\"\nmissing_docs = \"deny\"\n[clippy]\npanic = \"deny\"",
        );
        let good = table("[lints.rust]\nmissing_docs = \"deny\"\n[lints.clippy]\npanic = \"deny\"");
        let stale = table("[lints.rust]\nmissing_docs = \"deny\"");
        let differ = &["unsafe_code"];
        assert_eq!(table_problem("a/", &good, &shared, differ), None);
        assert!(table_problem("a/", &stale, &shared, differ).is_some());
    }
}
