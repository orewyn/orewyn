//! `cargo orewyn build`: one package file for each plugin crate.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};
use orewyn::plugin::{
    Manifest, SEPARATOR, documents_from_orewyn_toml, import_problems, manifests_from_wasm,
    wasm_with_data, wasm_with_manifests,
};

use crate::project::{self, Crate};
use crate::{bindings, registry_files, run};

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
    // In one build folder for many plugins, the SDK of each needs a name of its own.
    let shared = std::env::var_os("CARGO_BUILD_BUILD_DIR").is_some();
    let own = (shared && !env.is_empty()).then(|| sdk_of_its_own(&krate.name, release));
    if let Some(own) = &own {
        args.extend(["--config", own]);
    }
    run::cargo(&krate.dir, &args, &env)?;
    let profile = if release { "release" } else { "debug" };
    let built = folder
        .join(TARGET)
        .join(profile)
        .join(format!("{}.wasm", krate.name.replace('-', "_")));
    let wasm = fs::read(&built).with_context(|| format!("reading {}", built.display()))?;
    let problems = import_problems(&wasm, &manifests)?;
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

/// A cargo setting that gives the SDK of `plugin` files of its own in a build folder
/// that other plugins use, so that their bindings do not replace each other's. Cargo
/// names the files of a crate after its profile, so the number names the plugin. A
/// compiler flag would do it too, but would compile every dependency again for each.
// ponytail: two names with one hash share the files and so build again on each run;
// cargo's `profile-rustflags` can name the plugin itself once it is stable.
fn sdk_of_its_own(plugin: &str, release: bool) -> String {
    let mut hasher = DefaultHasher::new();
    plugin.hash(&mut hasher);
    // At least 256, above what a profile sets for speed, and within a u32.
    let units = 256 + hasher.finish() % u64::from(u32::MAX / 2);
    let profile = if release { "release" } else { "dev" };
    format!("profile.{profile}.package.orewyn-sdk.codegen-units={units}")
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
    use super::{Crate, PathBuf, build_folder, sdk_of_its_own};

    #[test]
    fn each_plugin_names_a_build_of_the_sdk_of_its_own() {
        assert_eq!(sdk_of_its_own("ff", true), sdk_of_its_own("ff", true));
        assert_ne!(sdk_of_its_own("ff", true), sdk_of_its_own("gg", true));
        assert!(sdk_of_its_own("ff", false).starts_with("profile.dev.package.orewyn-sdk."));
    }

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
