//! `cargo xtask check`: every check of the repository, run on the latest main
//! by one thread. With `--changed` it covers only what differs from main, as
//! the git hooks do ([ADR 0360](../../docs/adr/0360-check-what-changed-and-watch-main.md)).

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::workspace::{self, Member};
use crate::{hooks, standards, workspace_root};
use affected::Selection;

mod affected;
mod graph;
mod suite;

pub(crate) fn run(args: &[String]) -> Result<()> {
    let root = workspace_root();
    let fast = args.iter().any(|a| a == "--fast");
    let changed = args.iter().any(|a| a == "--changed");
    let members = workspace::members(&root)?;
    let scope = if changed {
        affected::since_main(&root)?
    } else {
        Selection::full()
    };
    hooks::ensure_installed()?;
    if !fast && scope.tests_anything() {
        suite::tools_installed(&root)?;
    }
    static_checks(&root, &members, &scope)?;
    if !fast {
        // Only the full check on main needs the parity recordings.
        suite::run(&root, &scope, !changed)?;
    }
    eprintln!("all checks passed");
    Ok(())
}

/// The checks that need no tests: format, lints, generated code, standards.
fn static_checks(root: &Path, members: &[Member], scope: &Selection) -> Result<()> {
    cargo(root, "format", &["fmt", "--all", "--check"])?;
    if let Some(packages) = scope.packages() {
        let mut args = vec!["clippy"];
        args.extend(packages);
        args.extend(["--all-targets", "--all-features", "--", "-D", "warnings"]);
        cargo(root, "clippy", &args)?;
    }
    cargo(root, "codegen", &["xtask", "codegen", "--check"])?;
    cargo(root, "contracts", &["xtask", "contracts", "--check"])?;
    cargo(root, "reference docs", &["xtask", "docs", "--check"])?;
    crate::events::check()?;
    crate::guides::check()?;
    crate::skills::check_all()?;
    crate::layering::run()?;
    standards::check(root, members)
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
