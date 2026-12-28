//! `cargo xtask check`: every check of the repository, run on the latest main
//! by one thread. With `--changed` it lints what differs from main and runs
//! only the tests of the changed files ([ADR-0197](../../docs/adr/ADR-0197-check-what-changed-and-watch-main.md)).
//! `--fast` leaves the tests out. `--tests` leaves out the static checks, the
//! templates and the skill examples: those have jobs of their own in a pull request.

use std::path::Path;
use std::process::Command;
use std::thread;

use anyhow::{Context, Result, anyhow, ensure};

use crate::workspace::{self, Member};
use crate::{hooks, standards, workspace_root};
use affected::{Selection, Step};

mod affected;
mod game;
mod graph;
mod narrow;
mod shard;
mod suite;

/// Set by the thread that watches main, the only one to run every test.
const FULL: &str = "OREWYN_FULL_CHECK";

pub(crate) fn run(args: &[String]) -> Result<()> {
    let root = workspace_root();
    let fast = args.iter().any(|a| a == "--fast");
    let changed = args.iter().any(|a| a == "--changed");
    let only_tests = args.iter().any(|a| a == "--tests");
    ensure!(
        !(fast && only_tests),
        "--fast leaves the tests out and --tests runs nothing else: use one of them"
    );
    ensure!(
        changed || fast || std::env::var_os(FULL).is_some(),
        "the full check is for the thread that watches main. Check your own change with \
         `cargo xtask check --changed`, which runs only the tests of the files you changed. \
         Watching main: {FULL}=1 cargo xtask check"
    );
    let members = workspace::members(&root)?;
    let mut scope = if changed {
        affected::since_main(&root)?
    } else {
        Selection::full()
    };
    if only_tests {
        scope.steps.retain(|step| *step == Step::Plugins);
    }
    hooks::ensure_installed()?;
    if !fast && scope.tests_anything() {
        suite::tools_installed(&root)?;
    }
    if !only_tests {
        static_checks(&root, &members, &scope, !changed && !fast)?;
    }
    if !fast {
        // Only the full check on main needs the parity recordings.
        suite::run(&root, &scope, !changed)?;
        // Again, for what the tests wrote.
        crate::instance_files::check(&root)?;
    }
    eprintln!("all checks passed");
    Ok(())
}

/// The checks that need no tests: format, lints, generated code, standards.
fn static_checks(root: &Path, members: &[Member], scope: &Selection, full: bool) -> Result<()> {
    cargo(root, "format", &["fmt", "--all", "--check"])?;
    // These read the files and build nothing, so they fail first.
    crate::layering::run()?;
    crate::instance_files::check(root)?;
    standards::check(root, members, full)?;
    // These two take tens of seconds, so they run only after a change to their
    // inputs, their output or their generator, and beside the lints.
    let codegen = scope.touches(&["schema/", "codegen", "generated", "version.rs"]);
    let contracts = scope.touches(&["wit/", "contracts", "witgen", "guest"]);
    let verify = ["--check".to_owned()];
    thread::scope(|threads| {
        let generated = threads.spawn(|| {
            if codegen {
                eprintln!("check: codegen");
                crate::codegen::run(&verify)?;
            }
            if contracts {
                eprintln!("check: contracts");
                crate::contracts::run(&verify)?;
            }
            anyhow::Ok(())
        });
        lints(root, scope)?;
        generated
            .join()
            .map_err(|_| anyhow!("a check of generated code panicked"))?
    })?;
    cargo(root, "reference docs", &["xtask", "docs", "--check"])?;
    crate::events::check()?;
    crate::guides::check()?;
    crate::skills::run(&[])
}

/// What compiles: the workspace, the game build and the fuzz targets. Each waits
/// mostly for the one core that reads the `orewyn` crate, so they run side by side,
/// in target folders of their own.
fn lints(root: &Path, scope: &Selection) -> Result<()> {
    thread::scope(|threads| {
        let game = threads.spawn(|| {
            if scope.touches(&[
                "crates/orewyn/",
                "crates/orewyn-behaviour/",
                "crates/orewyn-shared/",
                "Cargo.",
            ]) {
                game::check(root)?;
            }
            anyhow::Ok(())
        });
        let fuzz = threads.spawn(|| {
            if builds_fuzz_targets(scope) {
                // They are outside the workspace, so clippy does not see them.
                let args = "check --bins --locked --manifest-path test/fuzz/Cargo.toml \
                            --target-dir target/fuzz";
                cargo(root, "fuzz targets", &args.split(' ').collect::<Vec<_>>())?;
            }
            anyhow::Ok(())
        });
        if scope.lints_anything() {
            // Naming single crates would give the shared one other features, and so
            // compile again what an earlier run built. An unchanged crate costs nothing.
            let args = "clippy --workspace --all-targets --all-features -- -D warnings";
            cargo(root, "clippy", &args.split(' ').collect::<Vec<_>>())?;
        }
        for other in [game, fuzz] {
            other
                .join()
                .map_err(|_| anyhow!("a compile check panicked"))??;
        }
        anyhow::Ok(())
    })?;
    if scope.touches(&["crates/orewyn-sdk/", "crates/orewyn-macros/", "Cargo."]) {
        sdk_rustdoc(root)?;
    }
    Ok(())
}

/// Builds the rustdoc of the SDK for the two worlds that show the most of it, so that no link
/// is broken. In a smaller world a link to a call that the world does not have cannot resolve.
fn sdk_rustdoc(root: &Path) -> Result<()> {
    let deny = [("RUSTDOCFLAGS", "-D warnings")];
    let args = "doc --no-deps --manifest-path crates/orewyn-sdk/Cargo.toml --features report,";
    for world in ["block-plugin", "stateful-world-plugin"] {
        let args = format!("{args}{world}");
        let args: Vec<&str> = args.split(' ').collect();
        cargo_with(root, "rustdoc of the SDK", &args, &deny)?;
    }
    let args = "doc --no-deps --package orewyn-macros";
    let args: Vec<&str> = args.split(' ').collect();
    cargo_with(root, "rustdoc of the macros", &args, &deny)
}

/// Whether a changed path can stop a fuzz target from building.
fn builds_fuzz_targets(scope: &Selection) -> bool {
    scope.touches(&["crates/", "test/fuzz/", "Cargo.", "rust-toolchain"])
}

fn cargo(root: &Path, name: &str, args: &[&str]) -> Result<()> {
    cargo_with(root, name, args, &[])
}

fn cargo_with(root: &Path, name: &str, args: &[&str], env: &[(&str, &str)]) -> Result<()> {
    eprintln!("check: {name}");
    let status = Command::new(env!("CARGO"))
        .current_dir(root)
        .args(args)
        .envs(env.iter().copied())
        .status()
        .with_context(|| format!("running {name}"))?;
    ensure!(
        status.success(),
        "check failed: {name} (cargo {})",
        args.join(" ")
    );
    Ok(())
}
