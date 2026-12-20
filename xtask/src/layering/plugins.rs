//! Test and example plugins live outside the workspace. They may depend on
//! `loam-guest` and on no other Loam crate.

use std::fs;
use std::path::Path;

use anyhow::Result;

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
                for name in deps.into_iter().flat_map(toml::map::Map::keys) {
                    if name.starts_with("loam-") && name != "loam-guest" {
                        errors.push(format!(
                            "{} depends on {name}; a plugin may depend on loam-guest only",
                            manifest.display()
                        ));
                    }
                }
            }
        }
    }
    Ok(errors)
}
