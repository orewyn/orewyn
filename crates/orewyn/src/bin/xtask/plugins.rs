//! `cargo xtask plugins`: build the test and first-party plugins for
//! `wasm32-wasip2` and package the ones that carry a manifest.
//!
//! Plugins with the same dependencies build together, the others apart: the
//! bindings of two worlds cannot be compiled together, and one `cargo build` of
//! the plugin workspace would turn the features of all of them on for all of them.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;

use anyhow::{Context, Result, anyhow, bail, ensure};

use crate::cargo_orewyn::{self, deny_warnings};
use crate::workspace_root;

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
    let mut alike: BTreeMap<String, Vec<String>> = BTreeMap::new();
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
    // These have target folders of their own, so they build beside the others.
    thread::scope(|scope| {
        let provider = scope.spawn(|| crate::provider_fixture::build(&workspace_root(), &out));
        let engines = scope.spawn(|| crate::engine_plugins::build(&workspace_root(), &out));
        let own_wit = scope.spawn(|| {
            own_wit
                .iter()
                .try_for_each(|(dir, name)| build_with_wit(dir, &root, name, &out))
        });
        for names in alike.values() {
            build(&root, names)?;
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

const TARGET: &str = "wasm32-wasip2";

/// Fails early, with the fix, when the rust-std of the plugin target is missing.
fn ensure_target() -> Result<()> {
    let out = Command::new("rustc")
        .args(["--print", "target-libdir", "--target", TARGET])
        .output()
        .context("running rustc")?;
    let libdir = String::from_utf8_lossy(&out.stdout);
    ensure!(
        target_installed(Path::new(libdir.trim())),
        "{}",
        missing_target_message(rustup_available())
    );
    Ok(())
}

/// True when the libdir of the target holds a standard library.
fn target_installed(libdir: &Path) -> bool {
    fs::read_dir(libdir).is_ok_and(|mut d| {
        d.any(|e| e.is_ok_and(|e| e.file_name().to_string_lossy().starts_with("libcore")))
    })
}

fn rustup_available() -> bool {
    Command::new("rustup")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

fn missing_target_message(rustup: bool) -> String {
    if rustup {
        format!(
            "the {TARGET} target is not installed; run `rustup target add {TARGET}` and try again"
        )
    } else {
        format!(
            "the {TARGET} target is not installed and rustup was not found; orewyn needs rustup \
             (a Rust from a package manager such as Homebrew cannot add targets). Install it from \
             https://rustup.rs or with `brew install rustup`, then run `rustup target add {TARGET}`"
        )
    }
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

fn build(root: &Path, names: &[String]) -> Result<()> {
    let list = names.join(", ");
    eprintln!("plugins: {list}");
    let status = deny_warnings(&mut Command::new(env!("CARGO")))
        .current_dir(root)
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
/// and the package. It gets a target folder of its own: the bindings are an input of the SDK,
/// so in a shared folder cargo would compile the SDK and every plugin again on each run.
fn build_with_wit(dir: &Path, root: &Path, name: &str, out: &Path) -> Result<()> {
    eprintln!("plugin: {name}");
    let cargo_orewyn = cargo_orewyn::path(&workspace_root());
    let target = root.join("target/with-wit").join(name);
    let status = deny_warnings(&mut Command::new(cargo_orewyn))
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
    let built = root.join("target/wasm32-wasip2/release").join(&file);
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
    fs::write(out.join(&file), packaged)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn missing_libdir_is_not_installed() {
        assert!(!target_installed(Path::new("/nonexistent/orewyn/libdir")));
    }

    #[test]
    fn libdir_with_libcore_is_installed() {
        let dir = std::env::temp_dir().join(format!("orewyn-libdir-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap_or_default();
        fs::write(dir.join("libcore-abc.rlib"), b"").unwrap_or_default();
        assert!(target_installed(&dir));
        fs::remove_dir_all(&dir).unwrap_or_default();
    }

    #[test]
    fn message_names_the_fix() {
        assert!(missing_target_message(true).contains("rustup target add wasm32-wasip2"));
    }

    #[test]
    fn message_without_rustup_says_to_install_it() {
        let m = missing_target_message(false);
        assert!(m.contains("https://rustup.rs") && m.contains("brew install rustup"));
    }
}
