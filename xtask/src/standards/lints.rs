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

use crate::templates::SDK_PLUGINS;

/// The members that state their lints themselves, each with the `rust` lints
/// in which it may differ from the workspace.
const OWN_TABLES: [(&str, &[&str]); 2] = [
    ("crates/orewyn-guest", &["unsafe_code"]),
    ("crates/orewyn-sdk", &["unsafe_code", "unexpected_cfgs"]),
];

pub fn check(root: &Path, problems: &mut Vec<String>) -> Result<()> {
    let workspace = read(&root.join("Cargo.toml"))?;
    let shared = workspace
        .get("workspace")
        .and_then(|w| w.get("lints"))
        .and_then(Value::as_table)
        .context("the root Cargo.toml has no [workspace.lints]")?;
    let root_clippy = fs::read_to_string(root.join("clippy.toml"))?;
    for member in members(&workspace)?.into_iter().chain(SDK_PLUGINS) {
        let manifest = read(&root.join(member).join("Cargo.toml"))?;
        if let Some(problem) = manifest_problem(member, &manifest, shared) {
            problems.push(problem);
        }
        let own_clippy = root.join(member).join("clippy.toml");
        if own_clippy.exists() {
            let text = fs::read_to_string(&own_clippy)?;
            problems.extend(clippy_problems(member, &root_clippy, &text));
        }
    }
    Ok(())
}

/// The lints in which a crate that states its own table may differ, or `None`
/// for a member that inherits.
fn own_table(member: &str) -> Option<&'static [&'static str]> {
    let listed = OWN_TABLES.iter().find(|(m, _)| *m == member);
    listed
        .map(|(_, differ)| *differ)
        .or_else(|| SDK_PLUGINS.contains(&member).then_some(&[]))
}

/// The member paths of the workspace whose root manifest is `workspace`.
pub fn members(workspace: &Table) -> Result<Vec<&str>> {
    let members = workspace
        .get("workspace")
        .and_then(|w| w.get("members"))
        .and_then(Value::as_array)
        .context("the root Cargo.toml has no workspace members")?;
    Ok(members.iter().filter_map(Value::as_str).collect())
}

/// Reads and parses one manifest.
pub fn read(path: &Path) -> Result<Table> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}

/// What is wrong with the `[lints]` of one member, if anything.
fn manifest_problem(member: &str, manifest: &Table, shared: &Table) -> Option<String> {
    let lints = manifest.get("lints").and_then(Value::as_table);
    if let Some(differ) = own_table(member) {
        let without = |table: Option<&Table>| {
            let mut table = table.cloned().unwrap_or_default();
            if let Some(Value::Table(rust)) = table.get_mut("rust") {
                rust.retain(|name, _| !differ.contains(&name));
            }
            table
        };
        return (without(lints) != without(Some(shared))).then(|| {
            format!(
                "{member}/Cargo.toml: [lints] must equal [workspace.lints], apart from these: {differ:?}"
            )
        });
    }
    let inherits = lints
        .and_then(|l| l.get("workspace"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    (!inherits).then(|| format!("{member}/Cargo.toml: add `[lints]` with `workspace = true`"))
}

/// The lines of the root `clippy.toml` that a crate's own file leaves out.
fn clippy_problems(member: &str, root: &str, own: &str) -> Vec<String> {
    root.lines()
        .filter(|line| !line.trim().is_empty() && !own.lines().any(|l| l == *line))
        .map(|line| format!("{member}/clippy.toml: repeat this line of the root file: {line}"))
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
        let shared = table("[rust]\nunsafe_code = \"forbid\"");
        let good = table("[lints]\nworkspace = true");
        let none = table("[package]\nname = \"a\"");
        let own = table("[lints.rust]\nunsafe_code = \"forbid\"");
        assert_eq!(manifest_problem("crates/a", &good, &shared), None);
        assert!(manifest_problem("crates/a", &none, &shared).is_some());
        assert!(manifest_problem("crates/a", &own, &shared).is_some());
    }

    #[test]
    fn the_guest_table_equals_the_workspace_without_unsafe_code() {
        let shared = table(
            "[rust]\nunsafe_code = \"forbid\"\nmissing_docs = \"deny\"\n[clippy]\npanic = \"deny\"",
        );
        let good = table("[lints.rust]\nmissing_docs = \"deny\"\n[lints.clippy]\npanic = \"deny\"");
        let stale = table("[lints.rust]\nmissing_docs = \"deny\"");
        assert_eq!(
            manifest_problem("crates/orewyn-guest", &good, &shared),
            None
        );
        assert!(manifest_problem("crates/orewyn-guest", &stale, &shared).is_some());
    }

    #[test]
    fn an_sdk_plugin_states_the_whole_workspace_table() {
        let shared = table("[rust]\nunsafe_code = \"forbid\"");
        let good = table("[lints.rust]\nunsafe_code = \"forbid\"");
        let stale = table("[package]\nname = \"a\"");
        let plugin = SDK_PLUGINS[0];
        assert_eq!(manifest_problem(plugin, &good, &shared), None);
        assert!(manifest_problem(plugin, &stale, &shared).is_some());
    }

    #[test]
    fn a_crate_clippy_file_repeats_the_root() {
        let root = "a = 1\nb = [\n  2,\n]\n";
        assert!(clippy_problems("crates/a", root, "a = 1\nb = [\n  2,\n]\nc = 3\n").is_empty());
        assert_eq!(
            clippy_problems("crates/a", root, "b = [\n  2,\n]\n").len(),
            1
        );
    }
}
