//! An external dependency has one version requirement in the whole workspace.
//!
//! Two crates that ask for different versions of one dependency drift apart
//! and can compile it twice.
// ponytail: the versions are still repeated in each manifest. Upgrade path:
// move them to `[workspace.dependencies]` and require `workspace = true`.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use toml::{Table, Value};

use super::lints::{members, read};

const SECTIONS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

pub fn check(root: &Path, problems: &mut Vec<String>) -> Result<()> {
    let workspace = read(&root.join("Cargo.toml"))?;
    let mut manifests = Vec::new();
    for member in members(&workspace)? {
        manifests.push((
            member.to_owned(),
            read(&root.join(member).join("Cargo.toml"))?,
        ));
    }
    problems.extend(version_problems(&manifests));
    Ok(())
}

/// One problem for each dependency that has more than one version requirement.
fn version_problems(manifests: &[(String, Table)]) -> Vec<String> {
    // dependency -> version requirement -> the members that state it
    let mut seen: BTreeMap<&str, BTreeMap<&str, Vec<&str>>> = BTreeMap::new();
    for (member, manifest) in manifests {
        let tables = SECTIONS
            .iter()
            .filter_map(|s| manifest.get(*s).and_then(Value::as_table));
        for (name, spec) in tables.flatten() {
            if let Some(version) = version_of(spec) {
                let members = seen.entry(name).or_default().entry(version).or_default();
                members.push(member);
            }
        }
    }
    seen.iter()
        .filter(|(_, versions)| versions.len() > 1)
        .map(|(name, versions)| {
            let stated: Vec<String> = versions
                .iter()
                .map(|(version, members)| format!("\"{version}\" in {}", members.join(", ")))
                .collect();
            format!(
                "dependency {name} has more than one version: {}",
                stated.join("; ")
            )
        })
        .collect()
}

/// The version requirement of a registry dependency; `None` for a path one.
fn version_of(spec: &Value) -> Option<&str> {
    match spec {
        Value::String(version) => Some(version),
        Value::Table(table) => table.get("version").and_then(Value::as_str),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(member: &str, text: &str) -> (String, Table) {
        (member.to_owned(), toml::from_str(text).unwrap())
    }

    #[test]
    fn one_version_everywhere_passes() {
        let all = [
            manifest(
                "a",
                "[dependencies]\nserde = \"1.0.2\"\nb = { path = \"../b\" }",
            ),
            manifest(
                "b",
                "[dev-dependencies]\nserde = { version = \"1.0.2\", features = [\"derive\"] }",
            ),
        ];
        assert!(version_problems(&all).is_empty());
    }

    #[test]
    fn two_versions_of_one_dependency_are_a_problem() {
        let all = [
            manifest("a", "[dependencies]\nserde = \"1.0.2\""),
            manifest("b", "[build-dependencies]\nserde = \"1.0.1\""),
        ];
        let found = version_problems(&all);
        assert_eq!(found.len(), 1);
        assert!(found[0].contains("\"1.0.1\" in b"), "{found:?}");
    }
}
