//! What each crate may depend on.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use toml::{Table, Value};

use super::rules::CRATES;
use crate::workspace::{self, Member};

/// The crates that a plugin compiles, and `orewyn-macros`, which runs while it does.
const PLUGIN_SIDE: [&str; 3] = ["orewyn-sdk", "orewyn-shared", "orewyn-macros"];

/// Errors for a plugin-side crate that would put the instance into a plugin.
pub fn errors(root: &Path) -> Result<Vec<String>> {
    let mut errors = Vec::new();
    for name in PLUGIN_SIDE {
        let file = root.join("crates").join(name).join("Cargo.toml");
        let text = fs::read_to_string(&file).with_context(|| file.display().to_string())?;
        errors.extend(manifest_errors(name, &toml::from_str(&text)?));
    }
    let members = workspace::members(root)?;
    for member in &members {
        let file = root.join(&member.dir).join("Cargo.toml");
        let text = fs::read_to_string(&file).with_context(|| file.display().to_string())?;
        errors.extend(wasmtime_errors(&member.name, &toml::from_str(&text)?));
    }
    errors.extend(direction_errors(&members));
    Ok(errors)
}

/// The one crate that runs Wasmtime
/// ([ADR-0023](../../../docs/adr/ADR-0023-wasmtime-version.md)).
const WASMTIME_CRATE: &str = "orewyn-host";

/// Errors for another crate that builds Wasmtime into what it ships. Its tests may.
fn wasmtime_errors(name: &str, manifest: &Table) -> Option<String> {
    let names = |table: &str| {
        let dependencies = manifest.get(table).and_then(Value::as_table);
        dependencies.into_iter().flatten().any(|(key, dependency)| {
            let package = dependency.get("package").and_then(Value::as_str);
            package.unwrap_or(key) == "wasmtime"
        })
    };
    let ships = names("dependencies") || names("build-dependencies");
    (name != WASMTIME_CRATE && ships)
        .then(|| format!("only {WASMTIME_CRATE} may depend on wasmtime, not {name}"))
}

/// Errors for a crate without a row in [`CRATES`], or with a dependency on a
/// member of the workspace, also of its tests, that its row does not allow.
fn direction_errors(members: &[Member]) -> Vec<String> {
    let known = |name: &str| name == "orewyn" || PLUGIN_SIDE.contains(&name);
    let mut errors = Vec::new();
    for member in members.iter().filter(|m| !known(&m.name)) {
        let Some((_, allowed)) = CRATES.iter().find(|(name, _)| *name == member.name) else {
            errors.push(format!("{} has no row in layering/rules.rs", member.name));
            continue;
        };
        let used = members.iter().filter(|m| member.deps.contains(&m.name));
        errors.extend(
            used.filter(|m| !allowed.contains(&m.name.as_str()))
                .map(|m| format!("{} must not depend on {}", member.name, m.name)),
        );
    }
    errors
}

/// The harness of `orewyn-sdk` needs the instance, so the SDK may name `orewyn`
/// as an optional dependency only. Nothing else on the plugin side may.
fn manifest_errors(name: &str, manifest: &Table) -> Vec<String> {
    let dependencies = manifest.get("dependencies").and_then(Value::as_table);
    let mut errors = Vec::new();
    for (key, dependency) in dependencies.into_iter().flatten() {
        let package = dependency
            .get("package")
            .and_then(Value::as_str)
            .unwrap_or(key);
        let optional = dependency
            .get("optional")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if package == "wasmtime" || package == "orewyn" && !(optional && name == "orewyn-sdk") {
            errors.push(format!("{name} must not depend on {package}"));
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::{direction_errors, manifest_errors, wasmtime_errors};
    use crate::workspace::Member;

    fn member(name: &str, deps: &[&str]) -> Member {
        Member {
            name: name.to_owned(),
            deps: deps.iter().map(|d| (*d).to_owned()).collect(),
            ..Member::default()
        }
    }

    #[test]
    fn a_crate_depends_only_on_what_its_row_allows() {
        let telemetry = |deps| [member("orewyn", &[]), member("orewyn-telemetry", deps)];
        assert!(direction_errors(&telemetry(&["tracing"])).is_empty());
        assert_eq!(
            direction_errors(&telemetry(&["orewyn"])),
            ["orewyn-telemetry must not depend on orewyn"]
        );
        assert_eq!(
            direction_errors(&[member("orewyn-new", &[])]),
            ["orewyn-new has no row in layering/rules.rs"]
        );
    }

    #[test]
    fn only_the_host_ships_wasmtime() {
        let table = |text: &str| toml::from_str(text).unwrap_or_default();
        let ships = table("[dependencies]\nwasmtime = \"1\"");
        let tests = table("[dev-dependencies]\nwasmtime = \"1\"");
        assert!(wasmtime_errors("orewyn-host", &ships).is_none());
        assert!(wasmtime_errors("orewyn", &tests).is_none());
        assert!(wasmtime_errors("orewyn", &ships).is_some());
    }

    #[test]
    fn only_the_sdk_may_name_the_instance_and_only_as_optional() {
        let table = |text: &str| toml::from_str(text).unwrap_or_default();
        let optional = "[dependencies]\ni = { package = \"orewyn\", optional = true }";
        let required = "[dependencies]\norewyn = { path = \"x\" }";
        assert!(manifest_errors("orewyn-sdk", &table(optional)).is_empty());
        assert_eq!(manifest_errors("orewyn-shared", &table(optional)).len(), 1);
        assert_eq!(manifest_errors("orewyn-sdk", &table(required)).len(), 1);
    }
}
