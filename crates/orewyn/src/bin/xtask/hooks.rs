//! The git hooks in `.githooks/` and how they are installed.
//!
//! `pre-commit` runs `cargo xtask check --changed --fast` and `commit-msg` runs
//! `cargo xtask commit-msg`. No hook runs tests
//! ([ADR-0227](../../docs/adr/ADR-0227-no-tests-before-a-push.md)). Git uses them
//! once `core.hooksPath` points at `.githooks`, which a fresh clone does not do,
//! so `cargo xtask check` sets it on every run.

use std::path::Path;
use std::process::Command;

use anyhow::{Result, ensure};

use crate::workspace_root;

/// The hooks directory, relative to the workspace root.
const HOOKS_PATH: &str = ".githooks";

/// `cargo xtask install-hooks`: points git at the hooks in `.githooks/`.
pub(crate) fn install() -> Result<()> {
    let status = git(&workspace_root())
        .args(["config", "core.hooksPath", HOOKS_PATH])
        .status()?;
    ensure!(status.success(), "git config failed");
    eprintln!("git hooks installed from {HOOKS_PATH}/");
    Ok(())
}

/// Installs the hooks when this checkout does not use them yet. A source tree
/// that is not a git checkout has no hooks to install.
pub(crate) fn ensure_installed() -> Result<()> {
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
    use std::io::Write as _;
    use std::process::Stdio;

    use super::*;

    #[test]
    fn a_checkout_without_the_hooks_path_needs_the_hooks() {
        assert!(needs_install(true, ""));
        assert!(needs_install(true, ".git/hooks"));
    }

    /// The exit code of the test guard for a shell line.
    fn guard(line: &str) -> Option<i32> {
        let mut child = Command::new("sh")
            .arg(workspace_root().join(".claude/test-guard.sh"))
            .stdin(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let call = serde_json::json!({"tool_input": {"command": line}});
        child
            .stdin
            .take()?
            .write_all(call.to_string().as_bytes())
            .ok()?;
        child.wait().ok()?.code()
    }

    #[test]
    fn the_guard_lets_an_agent_run_only_lints_and_named_tests() {
        for line in [
            "cargo xtask check --changed --fast",
            "cargo nextest run -p orewyn --all-features --test it a_new_test",
            "OREWYN_FULL_CHECK=1 cargo xtask check",
        ] {
            assert_eq!(guard(line), Some(0), "{line}");
        }
        for line in [
            "cargo xtask check --changed",
            "cd x && timeout 600 cargo xtask check --changed > log 2>&1",
            "cargo nextest run -p orewyn",
            "cargo test --workspace",
        ] {
            assert_eq!(guard(line), Some(2), "{line}");
        }
    }

    #[test]
    fn an_installed_checkout_and_a_plain_source_tree_need_nothing() {
        assert!(!needs_install(true, HOOKS_PATH));
        assert!(!needs_install(false, ""));
    }
}
