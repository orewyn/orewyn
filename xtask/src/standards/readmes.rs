//! Each plugin that a user can install has a `README.md` next to its `orewyn.toml` that names
//! every plugin ID of the package, so that a user can find the keys to set
//! ([ADR 0283](../../../docs/adr/0283-every-plugin-has-a-readme.md)).

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

/// The directories whose packages are for users. The test plugins are fixtures of the host.
const DIRS: [&str; 1] = ["plugins/example"];
/// The first-party package that is a directory of its own.
const PACKAGES: [&str; 1] = ["plugins/anticheat"];

pub fn check(root: &Path, problems: &mut Vec<String>) -> Result<()> {
    for dir in DIRS {
        let entries = fs::read_dir(root.join(dir)).with_context(|| format!("reading {dir}"))?;
        for entry in entries {
            let name = format!("{dir}/{}", entry?.file_name().to_string_lossy());
            package(root, &name, problems)?;
        }
    }
    for name in PACKAGES {
        package(root, name, problems)?;
    }
    Ok(())
}

/// Checks the package in the folder `name`, if it is one.
fn package(root: &Path, name: &str, problems: &mut Vec<String>) -> Result<()> {
    let path = root.join(name);
    let Ok(manifest) = fs::read_to_string(path.join("orewyn.toml")) else {
        return Ok(());
    };
    let readme = fs::read_to_string(path.join("README.md")).ok();
    problems.extend(readme_problems(name, &manifest, readme.as_deref())?);
    Ok(())
}

/// What is wrong with the README of the package in `name`.
fn readme_problems(name: &str, manifest: &str, readme: Option<&str>) -> Result<Vec<String>> {
    let Some(readme) = readme else {
        return Ok(vec![format!(
            "{name}: add a README.md that says how to install and configure the plugin"
        )]);
    };
    let manifest: toml::Table =
        toml::from_str(manifest).with_context(|| format!("parsing {name}/orewyn.toml"))?;
    let plugins = manifest.get("plugin").and_then(toml::Value::as_array);
    Ok(plugins
        .into_iter()
        .flatten()
        .filter_map(|p| p.get("id").and_then(toml::Value::as_str))
        .filter(|id| !readme.contains(&format!("`{id}`")))
        .map(|id| format!("{name}/README.md: name the plugin ID `{id}`"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = "[[plugin]]\nid = \"a:b\"\n[[plugin]]\nid = \"a:b/c\"\n";

    fn problems(readme: Option<&str>) -> Vec<String> {
        readme_problems("plugins/example/b", MANIFEST, readme).unwrap_or_default()
    }

    #[test]
    fn a_readme_that_names_every_id_passes() {
        assert!(problems(Some("`a:b` and `a:b/c`")).is_empty());
    }

    #[test]
    fn a_missing_readme_is_a_problem() {
        assert_eq!(problems(None).len(), 1);
    }

    #[test]
    fn an_id_that_the_readme_does_not_name_is_a_problem() {
        let found = problems(Some("only `a:b/c`"));
        assert_eq!(found.len(), 1);
        assert!(found[0].contains("`a:b`"), "{found:?}");
    }
}
