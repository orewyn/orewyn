//! `cargo xtask check` for the coding standards that clippy cannot see
//! ([ADR 0126](../../docs/adr/0126-coding-standards-and-their-guardrails.md)).
//!
//! Each rule of [the coding standards](../../docs/design/coding-standards.md)
//! names the check that enforces it. The checks that are not a lint live here.

mod adr;
mod deps;
mod file_length;
mod independence;
mod lints;
mod locks;
mod naming;
mod skips;
mod test_layout;

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use toml::Table;

use crate::workspace::Member;

pub(crate) use locks::sync as sync_locks;

/// Runs every standards check and reports all problems at once.
pub(crate) fn check(root: &Path, members: &[Member]) -> Result<()> {
    eprintln!(
        "check: coding standards (lint inheritance, workspace dependencies, file length, test \
         layout, ADR numbers, lock files, plugin READMEs, recording skips, the name, no Satchel)"
    );
    let mut problems = Vec::new();
    for member in members {
        let dir = root.join(&member.dir);
        let manifest = read(&dir.join("Cargo.toml"))?;
        if !lints::has_own_table(&member.name) {
            problems.extend(lints::problem(&member.name, &manifest));
        }
        problems.extend(deps::problems(&member.name, &manifest));
        lints::check_clippy_file(root, &member.dir, &mut problems)?;
        file_length::check(root, &dir, &mut problems)?;
        test_layout::check(&member.dir, &dir.join("tests"), &mut problems)?;
    }
    // Fuzz targets are not members of the workspace.
    file_length::check(root, &root.join("test/fuzz"), &mut problems)?;
    lints::own_tables(root, members, &mut problems)?;
    adr::check(root, &mut problems)?;
    locks::check(root, &mut problems)?;
    skips::check(root, members, &mut problems)?;
    naming::check(root, &mut problems)?;
    independence::check(root, &mut problems)?;
    if !problems.is_empty() {
        bail!(
            "the coding standards are broken (docs/design/coding-standards.md):\n  {}",
            problems.join("\n  ")
        );
    }
    Ok(())
}

/// Reads and parses one manifest.
fn read(path: &Path) -> Result<Table> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}
