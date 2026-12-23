//! `cargo xtask check`: every check of the repository, run on the latest main
//! by one thread. With `--changed` it covers only what differs from main, as
//! the git hooks do ([ADR 0360](../../../docs/adr/0360-check-what-changed-and-watch-main.md)).
//! `cargo xtask commit-msg <file>`: the commit-msg hook.

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

use crate::workspace_root;
use affected::{Selection, Step};

mod affected;
mod graph;

/// The longest hand-written Rust file, in lines. Generated code is exempt.
const MAX_FILE_LINES: usize = 250;

/// Conventional commit types.
const COMMIT_TYPES: [&str; 11] = [
    "feat", "fix", "docs", "style", "refactor", "perf", "test", "build", "ci", "chore", "revert",
];

pub fn run(args: &[String]) -> Result<()> {
    let root = workspace_root();
    let fast = args.iter().any(|a| a == "--fast");
    let changed = args.iter().any(|a| a == "--changed");
    let scope = if changed {
        affected::since_main(&root)?
    } else {
        Selection::full()
    };
    crate::hooks::ensure_installed()?;
    if !fast && scope.tests_anything() {
        vanilla_data(&root)?;
        nextest_installed()?;
    }
    static_checks(&root, &scope)?;
    if !fast {
        // Only the full check on main needs the parity recordings.
        slow_checks(&root, &scope, !changed)?;
    }
    eprintln!("all checks passed");
    Ok(())
}

/// The checks that need no tests: format, lints, generated code, standards.
fn static_checks(root: &Path, scope: &Selection) -> Result<()> {
    step(root, "format", &["fmt", "--all", "--check"])?;
    if let Some(packages) = scope.packages() {
        let mut args = vec!["clippy"];
        args.extend(packages);
        args.extend(["--all-targets", "--all-features", "--", "-D", "warnings"]);
        step(root, "clippy", &args)?;
    }
    step(root, "codegen", &["xtask", "codegen", "--check"])?;
    step(root, "contracts", &["xtask", "contracts", "--check"])?;
    step(root, "reference docs", &["xtask", "docs", "--check"])?;
    crate::events::check()?;
    crate::guides::check()?;
    crate::skills::check_all()?;
    file_lengths(root)?;
    crate::layering::run()?;
    crate::standards::check()
}

/// The steps that build and run: plugins, tests, templates, skills, the gate.
fn slow_checks(root: &Path, scope: &Selection, full: bool) -> Result<()> {
    if scope.steps.contains(&Step::Plugins) {
        step(root, "plugins build", &["xtask", "plugins"])?;
    }
    if let Some(packages) = scope.packages() {
        // nextest runs every test binary at once; it does not run doc tests.
        let mut args = vec!["nextest", "run", "--all-features", "--no-tests=pass"];
        args.extend(packages);
        // Tests that need a vanilla recording skip without it, except in the full check.
        let require = [("OREWYN_PARITY_REQUIRE", "1")];
        step_with(root, "tests", &args, if full { &require } else { &[] })?;
    }
    if let Some(packages) = scope.doc_packages() {
        let mut args = vec!["test", "--all-features", "--doc"];
        args.extend(packages);
        step(root, "doc tests", &args)?;
    }
    if scope.steps.contains(&Step::Templates) {
        step(root, "templates", &["xtask", "templates"])?;
    }
    if scope.steps.contains(&Step::SkillExamples) {
        step(
            root,
            "skill examples and install",
            &["xtask", "skills-examples"],
        )?;
    }
    if scope.steps.contains(&Step::BenchGate) {
        // The growth-curve gate ([ADR 0058](../../../docs/adr/0058-the-bench-gate-in-the-commit-checks.md)).
        step(root, "bench gate", &["xtask", "bench", "--gate"])?;
    }
    Ok(())
}

fn step(root: &Path, name: &str, cargo_args: &[&str]) -> Result<()> {
    step_with(root, name, cargo_args, &[])
}

fn step_with(root: &Path, name: &str, cargo_args: &[&str], env: &[(&str, &str)]) -> Result<()> {
    eprintln!("check: {name}");
    let status = Command::new(env!("CARGO"))
        .current_dir(root)
        .args(cargo_args)
        .envs(env.iter().copied())
        .status()
        .with_context(|| format!("running {name}"))?;
    ensure!(
        status.success(),
        "check failed: {name} (cargo {})",
        cargo_args.join(" ")
    );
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

/// Hand-written Rust files must stay short: split a long one into modules.
fn file_lengths(root: &Path) -> Result<()> {
    eprintln!("check: file length (at most {MAX_FILE_LINES} lines)");
    let mut long = Vec::new();
    for dir in ["crates", "xtask", "fuzz"] {
        collect_long(&root.join(dir), &mut long)?;
    }
    if !long.is_empty() {
        bail!(
            "these files are longer than {MAX_FILE_LINES} lines; split them into modules:\n  {}",
            long.join("\n  ")
        );
    }
    Ok(())
}

fn collect_long(dir: &Path, out: &mut Vec<String>) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if path.is_dir() {
            if !matches!(name, "generated" | "target" | "corpus" | "artifacts") {
                collect_long(&path, out)?;
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            let lines = fs::read_to_string(&path)?.lines().count();
            if lines > MAX_FILE_LINES {
                out.push(format!("{} ({lines} lines)", path.display()));
            }
        }
    }
    Ok(())
}

/// Checks a commit message: a conventional commit subject, and a `fix`
/// commit must change a test (a regression test comes before the fix).
pub fn commit_msg(args: &[String]) -> Result<()> {
    let file = args
        .first()
        .context("usage: cargo xtask commit-msg <message file>")?;
    let message = fs::read_to_string(file)?;
    let subject = message
        .lines()
        .find(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .unwrap_or_default();
    let kind = subject.split([':', '(', '!']).next().unwrap_or_default();
    if subject.starts_with("Merge ") {
        return Ok(());
    }
    ensure!(
        COMMIT_TYPES.contains(&kind) && subject.contains(": "),
        "the subject {subject:?} is not a conventional commit, such as `feat(edge): send keep-alives`"
    );
    if kind == "fix" {
        let output = Command::new("git")
            .args(["diff", "--cached", "--name-only"])
            .output()?;
        let staged = String::from_utf8_lossy(&output.stdout);
        let has_test = staged
            .lines()
            .any(|f| f.contains("/tests/") || f.contains("test") || f.starts_with("fuzz/"));
        ensure!(
            has_test,
            "a fix commit must add or change a regression test that fails without the fix"
        );
    }
    Ok(())
}
