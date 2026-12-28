//! The tests and slow steps of a check run, and what they need.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;

use anyhow::{Result, anyhow, ensure};

use super::affected::{Selection, Step};
use super::narrow::Tests;
use super::shard::Shard;
use super::{cargo, cargo_with};

/// Fails before any building, with the fix, when the data or a tool is missing.
pub(super) fn tools_installed(root: &Path) -> Result<()> {
    vanilla_data(root)?;
    nextest_installed()
}

/// The steps that build and run: plugins, tests, templates and skill examples.
/// No benchmark runs here: performance never fails a check
/// ([ADR-0208](../../../docs/adr/ADR-0208-performance-does-not-block-merges.md)).
pub(super) fn run(root: &Path, scope: &Selection, full: bool) -> Result<()> {
    let shard = Shard::from_env()?;
    let with_plugins = scope.steps.contains(&Step::Plugins);
    if let Some(tests) = &scope.tests {
        changed_tests(root, tests, with_plugins, &shard)?;
    } else {
        if with_plugins {
            cargo(root, "plugins build", &["xtask", "plugins"])?;
        }
        every_test(root, full, &shard)?;
    }
    if !shard.is_first() {
        return Ok(());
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

/// World generation is number crunching, so the full run optimises it. A
/// thread's own run does not: compiling takes it longer than the slow tests
/// ([ADR i555](../../../../../../docs/adr/ADR-0387-dev-builds-are-not-optimised.md)).
const OPTIMISED: &str = "profile.dev.package.orewyn.opt-level=2";

fn every_test(root: &Path, full: bool, shard: &Shard) -> Result<()> {
    // nextest runs every test binary at once; it does not run doc tests.
    let mut args = vec![
        "nextest",
        "run",
        "--all-features",
        "--workspace",
        "--config",
        OPTIMISED,
    ];
    args.extend(shard.args());
    // Tests that need a vanilla recording skip without it, except in the full check.
    let require = [("OREWYN_PARITY_REQUIRE", "1")];
    cargo_with(root, "tests", &args, if full { &require } else { &[] })?;
    if !shard.is_first() {
        return Ok(());
    }
    let docs = ["test", "--all-features", "--doc", "--workspace"];
    cargo(
        root,
        "doc tests",
        &[&docs[..], &["--config", OPTIMISED]].concat(),
    )
}

/// The tests of the change. Only their crates and targets are built. The plugins
/// that the tests load build at the same time.
fn changed_tests(root: &Path, tests: &Tests, with_plugins: bool, shard: &Shard) -> Result<()> {
    let filter = tests.filters.iter().cloned().collect::<Vec<_>>();
    let filter = filter.join(" | ");
    // Only the crates with a selected test, so that a small crate does not build
    // every test binary of the workspace.
    let mut args = vec!["nextest", "run", "--all-features"];
    for package in &tests.packages {
        args.extend(["--package", package.as_str()]);
    }
    args.extend(tests.targets.iter().map(String::as_str));
    if with_plugins {
        crate::cargo_orewyn::build(root)?;
        eprintln!("check: plugins build");
        thread::scope(|scope| {
            let plugins = scope.spawn(crate::plugins::build_all);
            if !tests.filters.is_empty() {
                let build = [&*args, &["--no-run"]].concat();
                cargo(root, "build of the tests of the changed files", &build)?;
            }
            plugins
                .join()
                .map_err(|_| anyhow!("the build of the plugins panicked"))?
        })?;
    }
    if !tests.filters.is_empty() {
        args.extend(["--no-tests=pass", "-E", filter.as_str()]);
        args.extend(shard.args());
        cargo(root, "tests of the changed files", &args)?;
    }
    if shard.is_first() && !tests.docs.is_empty() {
        // One call for all, with the features of the tests: another set of features
        // would compile the library again.
        let mut args = vec!["test", "--workspace", "--all-features", "--doc", "--"];
        args.extend(tests.docs.iter().map(String::as_str));
        cargo(root, "doc tests", &args)?;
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
