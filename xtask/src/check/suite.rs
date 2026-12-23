//! The tests and slow steps of a check run, and what they need.

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Result, ensure};

use super::affected::{Selection, Step};
use super::{cargo, cargo_with};

/// Fails before any building, with the fix, when the data or a tool is missing.
pub(super) fn tools_installed(root: &Path) -> Result<()> {
    vanilla_data(root)?;
    nextest_installed()
}

/// The steps that build and run: plugins, tests, templates and skill examples.
/// No benchmark runs here: performance never fails a check
/// ([ADR 0505](../../../docs/adr/0505-performance-does-not-block-merges.md)).
pub(super) fn run(root: &Path, scope: &Selection, full: bool) -> Result<()> {
    if scope.steps.contains(&Step::Plugins) {
        cargo(root, "plugins build", &["xtask", "plugins"])?;
    }
    if let Some(packages) = scope.packages() {
        // nextest runs every test binary at once; it does not run doc tests.
        let mut args = vec!["nextest", "run", "--all-features", "--no-tests=pass"];
        args.extend(packages);
        // Tests that need a vanilla recording skip without it, except in the full check.
        let require = [("OREWYN_PARITY_REQUIRE", "1")];
        cargo_with(root, "tests", &args, if full { &require } else { &[] })?;
    }
    if let Some(packages) = scope.doc_packages() {
        let mut args = vec!["test", "--all-features", "--doc"];
        args.extend(packages);
        cargo(root, "doc tests", &args)?;
    }
    if scope.steps.contains(&Step::Templates) {
        cargo(root, "templates", &["xtask", "templates"])?;
    }
    if scope.steps.contains(&Step::SkillExamples) {
        cargo(
            root,
            "skill examples and install",
            &["xtask", "skills-examples"],
        )?;
    }
    Ok(())
}

/// The tests read `data/vanilla/<version>/`. Without it they fail one by one
/// after minutes of building, so the full check stops here with the remedy.
fn vanilla_data(root: &Path) -> Result<()> {
    let has_version = fs::read_dir(root.join("data/vanilla"))
        .is_ok_and(|entries| entries.flatten().any(|e| e.path().is_dir()));
    ensure!(
        has_version,
        "the tests need data/vanilla/<version>/: run `cargo xtask extract-data` once (Java 25 or \
         newer; `--java <path>` picks the binary)"
    );
    Ok(())
}

/// Fails before any building, with the fix, when nextest is missing.
fn nextest_installed() -> Result<()> {
    let found = Command::new(env!("CARGO"))
        .args(["nextest", "--version"])
        .output()
        .is_ok_and(|o| o.status.success());
    ensure!(
        found,
        "the tests need cargo-nextest: run `cargo install cargo-nextest --locked` once, or \
         unpack https://get.nexte.st/latest/linux (or /mac) into ~/.cargo/bin"
    );
    Ok(())
}
