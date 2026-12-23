//! Test and example plugins live outside the workspace. They may depend on
//! `orewyn-guest` and `orewyn-sdk`, their tests also on the harness `orewyn-sdk-test`,
//! and on no other orewyn crate. A template (under `templates/`)
//! may depend on the SDK crates and on no host crate
//! ([ADR 0085](../../../docs/adr/0085-the-sdk-crate-layout-and-the-orewyn-crate-name.md)).
//! So may a first-party SDK plugin (under `plugins/anticheat/`).

use std::fs;
use std::path::Path;

use anyhow::Result;

/// The orewyn crates that a test or example plugin may use.
const PLUGIN_CRATES: [&str; 2] = ["orewyn-guest", "orewyn-sdk"];

/// True when a plugin may have `name` in this dependency table. The harness runs
/// a host, so only tests may use it.
fn plugin_may_use(table: &str, name: &str) -> bool {
    !name.starts_with("orewyn-")
        || PLUGIN_CRATES.contains(&name)
        || (table == "dev-dependencies" && name == "orewyn-sdk-test")
}

/// Errors for every plugin crate under `plugins/`.
pub fn errors(root: &Path) -> Result<Vec<String>> {
    let mut errors = Vec::new();
    for group in ["test", "example"] {
        let dir = root.join("plugins").join(group);
        if !dir.exists() {
            continue;
        }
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
                    if !plugin_may_use(table, name) {
                        errors.push(format!(
                            "{} depends on {name}; a plugin may depend on orewyn-guest and orewyn-sdk only",
                            manifest.display()
                        ));
                    }
                }
            }
        }
    }
    errors.extend(templates(root)?);
    Ok(errors)
}

/// The orewyn crates that a template may use.
const SDK_CRATES: [&str; 2] = ["orewyn-sdk", "orewyn-sdk-test"];

/// Every `Cargo.toml` below `templates/`, however deep.
fn manifests(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "target") {
                manifests(&path, out)?;
            }
        } else if path.file_name().is_some_and(|n| n == "Cargo.toml") {
            out.push(path);
        }
    }
    Ok(())
}

/// The folders whose crates are built on the SDK alone.
const SDK_DIRS: [&str; 2] = ["templates", "plugins/anticheat"];

fn templates(root: &Path) -> Result<Vec<String>> {
    let mut found = Vec::new();
    for dir in SDK_DIRS {
        manifests(&root.join(dir), &mut found)?;
    }
    let mut errors = Vec::new();
    for manifest in found {
        let doc: toml::Table = toml::from_str(&fs::read_to_string(&manifest)?)?;
        for table in ["dependencies", "dev-dependencies", "build-dependencies"] {
            let deps = doc.get(table).and_then(toml::Value::as_table);
            for (key, dep) in deps.into_iter().flatten() {
                // A dependency can be renamed: `orewyn = { package = "orewyn-sdk" }`.
                let name = dep
                    .get("package")
                    .and_then(toml::Value::as_str)
                    .unwrap_or(key);
                if name.starts_with("orewyn-") && !SDK_CRATES.contains(&name) || name == "wasmtime"
                {
                    errors.push(format!(
                        "{} depends on {name}; a template or SDK plugin may depend on the SDK crates only",
                        manifest.display()
                    ));
                }
            }
        }
    }
    Ok(errors)
}

#[cfg(test)]
mod tests {
    use super::plugin_may_use;

    #[test]
    fn only_the_tests_of_a_plugin_may_use_the_harness() {
        assert!(plugin_may_use("dev-dependencies", "orewyn-sdk-test"));
        assert!(!plugin_may_use("dependencies", "orewyn-sdk-test"));
        assert!(!plugin_may_use("dev-dependencies", "orewyn-host"));
    }
}
