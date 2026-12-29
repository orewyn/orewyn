//! `cargo xtask plugins`: build the test and first-party plugins for
//! `wasm32-wasip2` and package the ones that carry a manifest.
//!
//! Plugins with the same dependencies build together, the others apart: the
//! bindings of two worlds cannot be compiled together, and one `cargo build` of
//! the plugin workspace would turn the features of all of them on for all of them.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

use anyhow::{Context, Result, anyhow, bail, ensure};

use crate::cargo_orewyn::{self, deny_warnings, with_bindings};
use crate::workspace_root;

mod target;

use target::{TARGET, ensure_target};

/// The plugin names of one `cargo build`.
type Group = Vec<String>;

/// Builds every plugin of `test/plugins/` and writes the packages.
pub fn run(_args: &[String]) -> Result<()> {
    cargo_orewyn::build(&workspace_root())?;
    build_all()
}

/// Builds the plugins with the `cargo orewyn` that is there. It uses only target
/// folders of its own, so another build in the workspace can go on beside it.
pub(crate) fn build_all() -> Result<()> {
    ensure_target()?;
    let root = workspace_root().join("test/plugins");
    let manifest = fs::read_to_string(root.join("Cargo.toml"))?;
    let doc: toml::Table = toml::from_str(&manifest)?;
    let members = doc
        .get("workspace")
        .and_then(|w| w.get("members"))
        .and_then(toml::Value::as_array)
        .context("test/plugins/Cargo.toml has no workspace members")?;
    let out = root.join("target/packages");
    fs::create_dir_all(&out)?;
    let mut alike: BTreeMap<String, Group> = BTreeMap::new();
    let mut packages = Vec::new();
    let mut own_wit = Vec::new();
    for member in members.iter().filter_map(toml::Value::as_str) {
        let dir = root.join(member);
        let manifest = fs::read_to_string(dir.join("Cargo.toml"))?;
        let name = package_name(&dir, &manifest)?;
        if dir.join("wit").exists() {
            own_wit.push((dir, name));
        } else {
            let group = alike.entry(dependencies(&manifest)?).or_default();
            group.push(name.clone());
            packages.push((dir, name));
        }
    }
    let (largest, rest) = lanes(alike.into_values().collect());
    let main_target = root.join("target");
    let rest_target = main_target.join("rest");
    // These have target folders of their own, so they build beside the others.
    thread::scope(|scope| {
        let provider = scope.spawn(|| crate::provider_fixture::build(&workspace_root(), &out));
        let engines = scope.spawn(|| crate::engine_plugins::build(&workspace_root(), &out));
        let own_wit = scope.spawn(|| {
            own_wit
                .iter()
                .try_for_each(|(dir, name)| build_with_wit(dir, &root, name, &out))
        });
        let others = scope.spawn(|| build_groups(&root, &rest_target, &rest));
        build_groups(&root, &main_target, &largest)?;
        others
            .join()
            .map_err(|_| anyhow!("the build of the plugins panicked"))??;
        // The tests and the packages read every plugin from the main folder.
        for name in rest.iter().flatten() {
            copy_built(&rest_target, &main_target, name)?;
        }
        for (dir, name) in &packages {
            package(&root, dir, name, &out)?;
        }
        for other in [provider, engines, own_wit] {
            other
                .join()
                .map_err(|_| anyhow!("the build of a fixture panicked"))??;
        }
        anyhow::Ok(())
    })?;
    eprintln!("plugins built; packages are in {}", out.display());
    Ok(())
}

fn package_name(dir: &Path, manifest: &str) -> Result<String> {
    let doc: toml::Table = toml::from_str(manifest)?;
    doc.get("package")
        .and_then(|p| p.get("name"))
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
        .with_context(|| format!("{} has no package name", dir.display()))
}

/// What the manifest says beyond the name and the lints: the dependencies with
/// their features. Two plugins that say the same give no feature to each other.
fn dependencies(manifest: &str) -> Result<String> {
    let mut doc: toml::Table = toml::from_str(manifest)?;
    for own in ["package", "lib", "lints"] {
        doc.remove(own);
    }
    Ok(doc.to_string())
}

/// Splits the groups into the largest one and the others, which build at the same
/// time. Which lane a group takes does not depend on timing, so each build finds
/// what the last one left in its folder.
// ponytail: two lanes; balance more of them by build time when the others take
// longer than the largest group.
fn lanes(mut groups: Vec<Group>) -> (Vec<Group>, Vec<Group>) {
    groups.sort_by_key(|group| Reverse(group.len()));
    let rest = groups.split_off(groups.len().min(1));
    (groups, rest)
}

/// Builds one group after another in the target folder `target`. Cargo locks a
/// target folder, so each lane needs its own.
fn build_groups(root: &Path, target: &Path, groups: &[Group]) -> Result<()> {
    groups
        .iter()
        .try_for_each(|names| build(root, target, names))
}

fn copy_built(from: &Path, to: &Path, name: &str) -> Result<()> {
    let built = release_file(from, name);
    let copy = release_file(to, name);
    fs::copy(&built, &copy).with_context(|| format!("copying {}", built.display()))?;
    Ok(())
}

fn release_file(target: &Path, name: &str) -> PathBuf {
    let file = format!("{}.wasm", name.replace('-', "_"));
    target.join(TARGET).join("release").join(file)
}

fn build(root: &Path, target: &Path, names: &[String]) -> Result<()> {
    let list = names.join(", ");
    eprintln!("plugins: {list}");
    let status = deny_warnings(&mut Command::new(env!("CARGO")))
        .current_dir(root)
        .env("CARGO_TARGET_DIR", target)
        .args(["build", "--release", "--target", TARGET])
        .args(names.iter().flat_map(|name| ["-p", name]))
        .status()
        .with_context(|| format!("building {list}"))?;
    ensure!(
        status.success(),
        "one of these plugins failed to build: {list}"
    );
    Ok(())
}

/// A plugin with its own WIT needs generated bindings: `cargo orewyn build` makes them
/// and the package.
fn build_with_wit(dir: &Path, root: &Path, name: &str, out: &Path) -> Result<()> {
    eprintln!("plugin: {name}");
    let cargo_orewyn = cargo_orewyn::path(&workspace_root());
    let target = root.join("target/with-wit").join(name);
    let status = with_bindings(&workspace_root(), &mut Command::new(cargo_orewyn), name)
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", &target)
        .args(["orewyn", "build", "--release"])
        .status()
        .with_context(|| format!("building {name}"))?;
    ensure!(status.success(), "plugin {name} failed to build");
    let built = target.join("orewyn").join(format!("{name}.wasm"));
    let file = format!("{}.wasm", name.replace('-', "_"));
    fs::copy(&built, out.join(file)).with_context(|| format!("copying {}", built.display()))?;
    Ok(())
}

/// Adds `manifest.toml` as the `orewyn:manifest` section, when the plugin has one.
fn package(root: &Path, dir: &Path, name: &str, out: &Path) -> Result<()> {
    let file = format!("{}.wasm", name.replace('-', "_"));
    let built = release_file(&root.join("target"), name);
    let wasm = fs::read(&built).with_context(|| format!("reading {}", built.display()))?;
    // A crate on the SDK has an `orewyn.toml`; the older test plugins a `manifest.toml`.
    let (manifest, text) = if dir.join("orewyn.toml").exists() {
        let path = dir.join("orewyn.toml");
        let text = orewyn::plugin::documents_from_orewyn_toml(&fs::read_to_string(&path)?)
            .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
        (path, text)
    } else if dir.join("manifest.toml").exists() {
        let path = dir.join("manifest.toml");
        let text = fs::read_to_string(&path)?;
        (path, text)
    } else {
        return Ok(());
    };
    let packaged = orewyn::plugin::wasm_with_manifests(&wasm, &text);
    let manifests = orewyn::plugin::manifests_from_wasm(&packaged)
        .map_err(|e| anyhow::anyhow!("{}: {e}", manifest.display()))?;
    if manifests.is_empty() {
        bail!("{} holds no manifest", manifest.display());
    }
    let problems = orewyn::plugin::import_problems(&wasm, &manifests)?;
    ensure!(
        problems.is_empty(),
        "{}\n  {}",
        manifest.display(),
        problems.join("\n  ")
    );
    fs::write(out.join(&file), packaged)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_largest_group_builds_apart_from_the_others() {
        let group = |n: usize| vec![String::new(); n];
        let (largest, rest) = lanes(vec![group(1), group(3), group(2)]);
        assert_eq!(largest, [group(3)]);
        assert_eq!(rest, [group(2), group(1)]);
    }

    #[test]
    fn only_plugins_with_the_same_dependencies_and_features_build_together() {
        let manifest = |name: &str, feature: &str| {
            let sdk = format!("orewyn = {{ path = \"sdk\", features = [\"{feature}\"] }}");
            dependencies(&format!(
                "[package]\nname = \"{name}\"\n[dependencies]\n{sdk}"
            ))
            .unwrap()
        };
        assert_eq!(manifest("a", "plugin"), manifest("b", "plugin"));
        assert_ne!(manifest("a", "plugin"), manifest("a", "world-plugin"));
    }
}
