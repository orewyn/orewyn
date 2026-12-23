//! `cargo xtask check` for the coding standards that clippy cannot see
//! ([ADR 0126](../../../docs/adr/0126-coding-standards-and-their-guardrails.md)).
//!
//! Each rule of [the coding standards](../../../docs/design/coding-standards.md)
//! names the check that enforces it. The checks that are not a lint live here.

mod adr;
mod deps;
mod lints;
mod locks;
mod naming;
mod readmes;
mod skips;
mod test_layout;

use anyhow::{Result, bail};

use crate::workspace_root;

pub use locks::sync as sync_locks;

/// Runs every standards check and reports all problems at once.
pub fn check() -> Result<()> {
    eprintln!(
        "check: coding standards (lint inheritance, dependency versions, lock files, test layout, \
         ADR numbers, plugin READMEs, \
         recording skips, the name)"
    );
    let root = workspace_root();
    let mut problems = Vec::new();
    lints::check(&root, &mut problems)?;
    deps::check(&root, &mut problems)?;
    adr::check(&root, &mut problems)?;
    locks::check(&root, &mut problems)?;
    test_layout::check(&root, &mut problems)?;
    readmes::check(&root, &mut problems)?;
    skips::check(&root, &mut problems)?;
    naming::check(&root, &mut problems)?;
    if !problems.is_empty() {
        bail!(
            "the coding standards are broken (docs/design/coding-standards.md):\n  {}",
            problems.join("\n  ")
        );
    }
    Ok(())
}
