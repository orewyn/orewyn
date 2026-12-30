//! Gives the crate the commit that it is built from, as `OREWYN_COMMIT`, for `/version`
//! ([ADR-3187](../../docs/adr/ADR-3187-plugins-may-replace-the-version-command.md)), and the
//! hash of the code of the prepared data file, as `OREWYN_CODE_HASH`
//! ([ADR-2971](../../docs/adr/ADR-2971-vanilla-tables-are-kept-in-a-prepared-binary-file.md)).

use std::env;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest as _, Sha256};

/// The crates that define or build a section of the prepared data file, and those of the
/// workspace that these stand on. A test fails when the crate of a section is not here.
const PREPARED_CRATES: [&str; 9] = [
    "orewyn",
    "orewyn-behaviour",
    "orewyn-datapack",
    "orewyn-model",
    "orewyn-nbt",
    "orewyn-prepared",
    "orewyn-random",
    "orewyn-shared",
    "orewyn-telemetry",
];

/// What `git` answers in this checkout, if there is a `git` and a checkout.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    out.status.success().then(|| text.trim().to_owned())
}

/// Every file at or under `path`.
fn files(path: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(path) else {
        found.push(path.to_owned());
        return;
    };
    for entry in entries.flatten() {
        files(&entry.path(), found);
    }
}

/// The hash of `Cargo.lock` and of the sources and manifests of [`PREPARED_CRATES`].
fn code_hash(root: &Path) -> std::io::Result<String> {
    let mut paths = vec![root.join("Cargo.lock")];
    for name in PREPARED_CRATES {
        let of_crate = root.join("crates").join(name);
        paths.extend([of_crate.join("Cargo.toml"), of_crate.join("src")]);
    }
    let mut found = Vec::new();
    for path in &paths {
        println!("cargo:rerun-if-changed={}", path.display());
        files(path, &mut found);
    }
    found.sort_unstable();
    let mut hash = Sha256::new();
    for path in found {
        let text = std::fs::read(&path)?;
        let name = path.strip_prefix(root).unwrap_or(&path);
        hash.update(name.to_string_lossy().as_bytes());
        hash.update((text.len() as u64).to_le_bytes());
        hash.update(text);
    }
    Ok(hash.finalize().iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    }))
}

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    let manifest = env::var("CARGO_MANIFEST_DIR").map_err(std::io::Error::other)?;
    let hash = code_hash(&Path::new(&manifest).join("../.."))?;
    println!("cargo:rustc-env=OREWYN_CODE_HASH={hash}");
    println!(
        "cargo:rustc-env=OREWYN_CODE_CRATES={}",
        PREPARED_CRATES.join(",")
    );
    // A build from a source archive has no checkout, and states its commit here.
    println!("cargo:rerun-if-env-changed=OREWYN_COMMIT");
    // The log grows with each commit and checkout. Cargo would run the script on every
    // build if the file were missing.
    let log = git(&["rev-parse", "--git-path", "logs/HEAD"]);
    if let Some(log) = log.filter(|log| Path::new(log).exists()) {
        println!("cargo:rerun-if-changed={log}");
    }
    let commit = env::var("OREWYN_COMMIT")
        .ok()
        .or_else(|| git(&["rev-parse", "--short=12", "HEAD"]))
        .unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=OREWYN_COMMIT={commit}");
    Ok(())
}
