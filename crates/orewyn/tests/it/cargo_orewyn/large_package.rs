//! A package of as many plugins as one package may hold.
#![allow(clippy::unwrap_used, reason = "a test fails by panicking")]

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::common::plugins::{self, Dir};

/// The most manifests in one package.
const PLUGINS: usize = 256;

/// The files of a crate of [`PLUGINS`] plugins that do nothing.
fn write_crate(dir: &Path) {
    let sdk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../orewyn-sdk");
    let cargo = format!(
        "[package]\nname = \"large_package\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\
         [lib]\ncrate-type = [\"cdylib\"]\n[workspace]\n\
         [dependencies]\norewyn = {{ package = \"orewyn-sdk\", path = '{}', \
         default-features = false, features = [\"plugin\"] }}\n\
         [profile.release]\nopt-level = \"s\"\npanic = \"abort\"\nstrip = true\n",
        sdk.display()
    );
    let mut manifest = String::new();
    let mut code = String::from("#![no_std]\nuse orewyn::prelude::*;\n");
    let mut names = Vec::new();
    for n in 0..PLUGINS {
        let id = format!("test:large/p{n}");
        writeln!(manifest, "[[plugin]]\nid = \"{id}\"\nversion = \"0.1.0\"").unwrap();
        writeln!(
            code,
            "#[orewyn::plugin(id = \"{id}\")]\n#[derive(Default)]\nstruct P{n};\n\
             #[orewyn::handlers(id = \"{id}\")]\nimpl P{n} {{}}"
        )
        .unwrap();
        names.push(format!("P{n}"));
    }
    writeln!(code, "orewyn::export!({});", names.join(", ")).unwrap();
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("Cargo.toml"), cargo).unwrap();
    fs::write(dir.join("orewyn.toml"), manifest).unwrap();
    fs::write(dir.join("src/lib.rs"), code).unwrap();
}

#[tokio::test]
async fn a_package_of_256_plugins_builds_and_loads() {
    let krate = Path::new(env!("CARGO_TARGET_TMPDIR")).join("large-package");
    write_crate(&krate);
    let out = Command::new(env!("CARGO_BIN_EXE_cargo-orewyn"))
        .current_dir(&krate)
        .args(["orewyn", "build", "--release"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let packages = tempfile::tempdir().unwrap().keep();
    fs::copy(
        krate.join("target/orewyn/large_package.wasm"),
        packages.join("large_package.wasm"),
    )
    .unwrap();
    let dir = Dir::from_parts(packages, Vec::new());

    let instance = plugins::start(&dir, "").await;

    assert!(instance.load_report().disabled.is_empty());
    assert_eq!(instance.load_report().loaded.len(), PLUGINS);
    instance.shutdown().await;
}
