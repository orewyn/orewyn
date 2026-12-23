//! The git hooks in `.githooks/` and how they are installed
//! ([ADR 0147](../../docs/adr/0147-hooks-install-themselves.md)).
//!
//! `pre-commit` runs `cargo xtask check --changed --fast` and `commit-msg` runs
//! `cargo xtask commit-msg`. No hook runs tests
//! ([ADR 0620](../../docs/adr/0620-no-tests-before-a-push.md)). Git uses them once `core.hooksPath` points at `.githooks`, which a fresh clone does
//! not do, so `cargo xtask check` sets it on every run.

use std::path::Path;
use std::process::Command;

use anyhow::{Result, ensure};

use crate::workspace_root;

/// The hooks directory, relative to the workspace root.
const HOOKS_PATH: &str = ".githooks";

/// `cargo xtask install-hooks`: points git at the hooks in `.githooks/`.
pub fn install() -> Result<()> {
    let status = git(&workspace_root())
        .args(["config", "core.hooksPath", HOOKS_PATH])
        .status()?;
    ensure!(status.success(), "git config failed");
    eprintln!("git hooks installed from {HOOKS_PATH}/");
    Ok(())
}

/// Installs the hooks when this checkout does not use them yet. A source tree
/// that is not a git checkout has no hooks to install.
pub fn ensure_installed() -> Result<()> {
    let root = workspace_root();
    let Ok(output) = git(&root).args(["config", "core.hooksPath"]).output() else {
        return Ok(());
    };
    let current = String::from_utf8_lossy(&output.stdout);
    if needs_install(root.join(".git").exists(), current.trim()) {
        install()?;
    }
    Ok(())
}

/// Whether a checkout with this `core.hooksPath` still needs the hooks.
fn needs_install(is_checkout: bool, hooks_path: &str) -> bool {
    is_checkout && hooks_path != HOOKS_PATH
}

fn git(root: &Path) -> Command {
    let mut command = Command::new("git");
    command.current_dir(root);
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checkout_without_the_hooks_path_needs_the_hooks() {
        assert!(needs_install(true, ""));
        assert!(needs_install(true, ".git/hooks"));
    }

    #[test]
    fn an_installed_checkout_and_a_plain_source_tree_need_nothing() {
        assert!(!needs_install(true, HOOKS_PATH));
        assert!(!needs_install(false, ""));
    }
}
