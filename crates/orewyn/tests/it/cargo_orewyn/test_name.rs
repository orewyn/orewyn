//! `cargo orewyn test <name>` runs only the tests whose names match.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use super::checkout;

#[test]
fn a_name_runs_only_the_tests_that_match() {
    let checkout = checkout();
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join("test-name");
    let krate = work.join("demo");
    let _ = fs::remove_dir_all(&krate);
    fs::create_dir_all(&work).unwrap();
    let cargo_orewyn = |dir: &Path, args: &[&str]| -> Output {
        Command::new(env!("CARGO_BIN_EXE_cargo-orewyn"))
            .current_dir(dir)
            .env("CARGO_TARGET_DIR", work.join("target"))
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .args(args)
            .output()
            .unwrap()
    };
    // The smallest example, outside the checkout, so its paths to the SDK are absolute.
    let example = checkout.join("test/plugins/motd");
    fs::create_dir_all(krate.join("src")).unwrap();
    fs::create_dir_all(krate.join("tests")).unwrap();
    for file in ["orewyn.toml", "src/lib.rs"] {
        fs::copy(example.join(file), krate.join(file)).unwrap();
    }
    let manifest = fs::read_to_string(example.join("Cargo.toml")).unwrap();
    let crates = format!("{}/crates/", checkout.display());
    fs::write(
        krate.join("Cargo.toml"),
        manifest.replace("../../../crates/", &crates),
    )
    .unwrap();
    // Plain tests, without the harness: the other one fails if it runs.
    let manifest = fs::read_to_string(krate.join("Cargo.toml")).unwrap();
    let harness = |line: &&str| !line.contains(r#"features = ["test"]"#);
    let manifest: Vec<&str> = manifest.lines().filter(harness).collect();
    fs::write(krate.join("Cargo.toml"), manifest.join("\n")).unwrap();
    fs::write(
        krate.join("tests/scenario.rs"),
        "#[test]\nfn wanted() {}\n\n#[test]\nfn other() {\n    panic!();\n}\n",
    )
    .unwrap();

    let out = cargo_orewyn(&krate, &["orewyn", "test", "wanted"]);
    assert!(out.status.success(), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("test wanted ... ok"), "{stdout}");

    let out = cargo_orewyn(&krate, &["orewyn", "test", "wanted", "other"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{stderr}");
    assert!(stderr.contains("usage: cargo orewyn test"), "{stderr}");
}
