//! `cargo orewyn build`: one package file for each plugin crate.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};
use orewyn::plugin::{
    Manifest, SEPARATOR, documents_from_orewyn_toml, manifests_from_wasm, wasm_with_data,
    wasm_with_manifests,
};

use crate::project::{self, Crate};
use crate::{bindings, imports, registry_files, run};

const TARGET: &str = "wasm32-wasip2";

/// Builds every plugin crate of the current folder. Returns the package files.
pub fn run(args: &[String]) -> Result<Vec<PathBuf>> {
    let release = args.iter().any(|a| a == "--release");
    ensure_target()?;
    let here = std::env::current_dir()?;
    let mut out = Vec::new();
    for krate in project::find(&here)? {
        out.push(build(&krate, release)?);
    }
    Ok(out)
}

/// Builds one crate and writes `target/orewyn/<name>.wasm`.
fn build(krate: &Crate, release: bool) -> Result<PathBuf> {
    let (file, documents, manifests) = read_manifests(krate)?;
    let env = bindings::environment(krate, &manifests)?;
    let mut args = vec!["build", "--target", TARGET, "-p", krate.name.as_str()];
    if release {
        args.push("--release");
    }
    let folder = build_folder(krate, !env.is_empty());
    let target_dir = folder.display().to_string();
    args.extend(["--target-dir", &target_dir]);
    run::cargo(&krate.dir, &args, &env)?;
    let profile = if release { "release" } else { "debug" };
    let built = folder
        .join(TARGET)
        .join(profile)
        .join(format!("{}.wasm", krate.name.replace('-', "_")));
    let wasm = fs::read(&built).with_context(|| format!("reading {}", built.display()))?;
    let names = imports::imported(&wasm)?;
    let problems: Vec<String> = manifests
        .iter()
        .flat_map(|m| imports::problems(m, &names))
        .collect();
    if !problems.is_empty() {
        bail!("{}\n  {}", file.display(), problems.join("\n  "));
    }
    let dir = krate.target.join("orewyn");
    fs::create_dir_all(&dir)?;
    let package = dir.join(format!("{}.wasm", krate.name));
    let bytes = wasm_with_manifests(&wasm, &documents);
    let bytes = wasm_with_data(&bytes, &registry_files::read(&krate.dir)?)
        .map_err(|e| anyhow::anyhow!("{}: {e}", krate.dir.join("data").display()))?;
    // Reads the package as an instance will, so that a wrong command fails here.
    let packaged =
        manifests_from_wasm(&bytes).map_err(|e| anyhow::anyhow!("{}: {e}", file.display()))?;
    registry_files::check(&packaged)?;
    fs::write(&package, bytes)?;
    eprintln!("package: {}", package.display());
    Ok(package)
}

/// The target folder of a build. The bindings are an input of the SDK, so in one
/// folder cargo would compile the SDK and every plugin of the workspace again
/// each time a crate with bindings of its own follows another crate.
fn build_folder(krate: &Crate, has_bindings: bool) -> PathBuf {
    if has_bindings {
        krate.target.join("orewyn/build").join(&krate.name)
    } else {
        krate.target.clone()
    }
}

/// Fails early, with the fix, when the standard library of the plugin target is missing.
fn ensure_target() -> Result<()> {
    let out = Command::new("rustc")
        .args(["--print", "target-libdir", "--target", TARGET])
        .output()
        .context("running rustc")?;
    let libdir = String::from_utf8_lossy(&out.stdout);
    let installed = fs::read_dir(Path::new(libdir.trim())).is_ok_and(|mut d| {
        d.any(|e| e.is_ok_and(|e| e.file_name().to_string_lossy().starts_with("libcore")))
    });
    ensure!(
        installed,
        "the {TARGET} target is not installed; run `rustup target add {TARGET}` and try again"
    );
    Ok(())
}

/// The path, the documents and the parsed manifests of a crate's `orewyn.toml`.
pub fn read_manifests(krate: &Crate) -> Result<(PathBuf, String, Vec<Manifest>)> {
    let file = krate.dir.join("orewyn.toml");
    let text = fs::read_to_string(&file).with_context(|| format!("reading {}", file.display()))?;
    let documents = documents_from_orewyn_toml(&text)
        .map_err(|e| anyhow::anyhow!("{}: {e}", file.display()))?;
    let manifests: Vec<Manifest> = documents
        .split(&format!("\n{SEPARATOR}\n"))
        .map(Manifest::parse)
        .collect::<Result<_, _>>()
        .map_err(|e| anyhow::anyhow!("{}: {e}", file.display()))?;
    Ok((file, documents, manifests))
}

#[cfg(test)]
mod tests {
    use super::{Crate, PathBuf, build_folder};

    #[test]
    fn a_crate_with_bindings_builds_in_a_folder_of_its_own() {
        let krate = Crate {
            name: "ff".to_owned(),
            dir: PathBuf::from("/w/ff"),
            target: PathBuf::from("/w/target"),
            platform_wit: None,
            wit: Vec::new(),
            stateful: false,
        };
        assert_eq!(build_folder(&krate, false), krate.target);
        assert_eq!(
            build_folder(&krate, true),
            PathBuf::from("/w/target/orewyn/build/ff")
        );
    }
}
