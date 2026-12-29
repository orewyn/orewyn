//! Test plugins live outside the workspace, under `test/plugins/`. They may depend
//! on `orewyn-sdk` and `orewyn-shared` and on no other Orewyn crate. An example
//! ([`EXAMPLES`]) may depend on the SDK only. The harness links the instance,
//! so both turn the SDK's feature `test` on in their dev-dependencies alone
//! ([ADR-0068](../../../docs/adr/ADR-0068-the-sdk-crate-layout-and-the-orewyn-crate-name.md)).

use std::fs;
use std::path::Path;

use anyhow::Result;

use crate::examples::EXAMPLES;
use crate::files;

/// The Orewyn crates that a test plugin may use.
const PLUGIN_CRATES: [&str; 2] = ["orewyn-sdk", "orewyn-shared"];

/// True when a plugin may have `name`.
fn plugin_may_use(name: &str) -> bool {
    !name.starts_with("orewyn") || PLUGIN_CRATES.contains(&name)
}

/// True when this dependency turns the harness on for the plugin itself, not only
/// for its tests.
fn harness_outside_tests(table: &str, dependency: &toml::Value) -> bool {
    table != "dev-dependencies"
        && dependency
            .get("features")
            .and_then(toml::Value::as_array)
            .is_some_and(|f| f.iter().any(|v| v.as_str() == Some("test")))
}

/// Errors for every plugin crate under `test/plugins/`.
pub fn errors(root: &Path) -> Result<Vec<String>> {
    let mut errors = Vec::new();
    let dir = root.join("test/plugins");
    if dir.exists() {
        for entry in fs::read_dir(&dir)? {
            let manifest = entry?.path().join("Cargo.toml");
            if !manifest.exists() {
                continue;
            }
            let doc: toml::Table = toml::from_str(&fs::read_to_string(&manifest)?)?;
            for table in ["dependencies", "dev-dependencies", "build-dependencies"] {
                let deps = doc.get(table).and_then(toml::Value::as_table);
                for (key, dep) in deps.into_iter().flatten() {
                    let name = dep
                        .get("package")
                        .and_then(toml::Value::as_str)
                        .unwrap_or(key);
                    if !plugin_may_use(name) || harness_outside_tests(table, dep) {
                        errors.push(format!(
                            "{} depends on {name}; a plugin may depend on orewyn-sdk and orewyn-shared, with the harness in its tests only",
                            manifest.display()
                        ));
                    }
                }
            }
        }
    }
    errors.extend(examples(root)?);
    Ok(errors)
}

/// The one Orewyn crate that an example may use.
const SDK_CRATE: &str = "orewyn-sdk";

fn examples(root: &Path) -> Result<Vec<String>> {
    // Every `Cargo.toml` of an example, however deep.
    let mut found = Vec::new();
    for example in EXAMPLES {
        let dir = root.join("test/plugins").join(example);
        if dir.exists() {
            found.extend(files::walk(&dir, &["target"])?);
        }
    }
    found.retain(|path| path.file_name().is_some_and(|n| n == "Cargo.toml"));
    let mut errors = Vec::new();
    for manifest in found {
        let doc: toml::Table = toml::from_str(&fs::read_to_string(&manifest)?)?;
        let shared = doc.get("workspace").and_then(|w| w.get("dependencies"));
        for table in [
            "dependencies",
            "dev-dependencies",
            "build-dependencies",
            "workspace",
        ] {
            let deps = if table == "workspace" {
                shared.and_then(toml::Value::as_table)
            } else {
                doc.get(table).and_then(toml::Value::as_table)
            };
            for (key, dep) in deps.into_iter().flatten() {
                if let Some(what) = dependency_error(table, key, dep) {
                    errors.push(format!("{} {what}", manifest.display()));
                }
            }
        }
    }
    Ok(errors)
}

/// What is wrong with the dependency `key` in `table` of an example, if anything.
fn dependency_error(table: &str, key: &str, dep: &toml::Value) -> Option<String> {
    let outside_tests = harness_outside_tests(table, dep);
    // Its package is named, and checked, in the workspace's table.
    if dep.get("workspace").and_then(toml::Value::as_bool) == Some(true) {
        return outside_tests.then(|| "uses the harness, which is for tests".to_owned());
    }
    // A dependency can be renamed: `orewyn = { package = "orewyn-sdk" }`.
    let name = dep
        .get("package")
        .and_then(toml::Value::as_str)
        .unwrap_or(key);
    let internal = name.starts_with("orewyn") && name != SDK_CRATE;
    (internal || name == "wasmtime" || outside_tests).then(|| {
        format!("depends on {name}; an example or SDK plugin may depend on the SDK crates only")
    })
}

#[cfg(test)]
mod tests {
    use super::{harness_outside_tests, plugin_may_use};

    #[test]
    fn only_the_tests_of_a_plugin_may_use_the_harness() {
        let harness = toml::from_str::<toml::Table>("features = [\"test\"]").unwrap_or_default();
        let harness = toml::Value::Table(harness);
        assert!(!harness_outside_tests("dev-dependencies", &harness));
        assert!(harness_outside_tests("dependencies", &harness));
        assert!(!plugin_may_use("orewyn"));
    }
}
