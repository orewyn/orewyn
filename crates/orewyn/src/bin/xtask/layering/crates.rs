//! What each crate may depend on.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use toml::{Table, Value};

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
    Ok(errors)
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
    use super::manifest_errors;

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
