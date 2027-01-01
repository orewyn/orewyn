//! `cargo xtask check` for the coding standards that clippy cannot see
//! ([ADR-0097](../../docs/adr/ADR-0097-coding-standards-and-their-guardrails.md)).
//!
//! Each rule of [the coding standards](../../docs/design/coding-standards.md)
//! names the check that enforces it. The checks that are not a lint live here.

mod adr;
mod allows;
mod clock;
mod complexity;
mod copies;
mod counts;
mod deps;
mod file_length;
mod idioms;
mod independence;
mod lints;
mod locks;
mod modules;
mod naming;
mod orphans;
mod ratchets;
mod releases;
mod rustdoc;
mod sdk;
mod seeds;
mod skips;
mod sources;
mod telemetry;
mod test_layout;
mod twin_types;
mod twins;
mod typed_text;
mod unused;
mod waits;

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use toml::Table;

use crate::workspace::Member;

pub(crate) use locks::sync as sync_locks;

/// Runs every standards check and reports all problems at once. The `full`
/// check also fails on what it cannot find out.
pub(crate) fn check(root: &Path, members: &[Member], full: bool) -> Result<()> {
    eprintln!(
        "check: coding standards (lint inheritance, workspace dependencies, file length, function \
         complexity, copied code, twin functions, twin types, unused code, repeated allows, unreached files, long \
         forms, test layout, fixed waits in tests, direct clock reads, ADR numbers, lock files, recording skips, telemetry names, the rustdoc and the conventions of the SDK, the name, standalone, \
         the oldest link version, seeded tests, the events of typed text, conflict markers, ratchets)"
    );
    let mut problems = Vec::new();
    let sources = sources::read(root)?;
    let words = unused::words(&sources);
    let shipped = unused::outside(&sources);
    let outside_tests = unused::words_outside_tests(&shipped);
    for member in members {
        let dir = root.join(&member.dir);
        let manifest = read(&dir.join("Cargo.toml"))?;
        if !lints::has_own_table(&member.name) {
            problems.extend(lints::problem(&member.name, &manifest));
        }
        problems.extend(deps::problems(&member.name, &manifest));
        copies::check(&sources, &member.dir, &mut problems);
        twins::check(&sources, &member.dir, &mut problems)?;
        unused::items(
            &shipped,
            &member.dir,
            &manifest,
            &words,
            &outside_tests,
            &mut problems,
        );
        unused::dependencies(
            &sources,
            &member.name,
            &member.dir,
            &manifest,
            &mut problems,
        );
        lints::check_clippy_file(root, &member.dir, &mut problems)?;
        file_length::check(root, &dir, &mut problems)?;
        test_layout::check(&member.dir, &dir.join("tests"), &mut problems)?;
    }
    // Fuzz targets are not members of the workspace.
    file_length::check(root, &root.join("test/fuzz"), &mut problems)?;
    complexity::check(&sources, &mut problems)?;
    allows::check(&sources, &mut problems);
    orphans::check(&sources, &mut problems);
    twin_types::check(&sources, &mut problems)?;
    idioms::check(&sources, &mut problems);
    rustdoc::check(&sources, &mut problems);
    sdk::check(root, &sources, &mut problems)?;
    lints::own_tables(root, members, &mut problems)?;
    adr::check(root, &mut problems)?;
    locks::check(root, &mut problems)?;
    skips::check(root, members, &mut problems)?;
    seeds::check(root, members, &mut problems)?;
    telemetry::check(root, members, &mut problems)?;
    typed_text::check(root, &mut problems)?;
    waits::check(root, &sources, &mut problems)?;
    clock::check(root, &sources, &mut problems)?;
    naming::check(root, &mut problems)?;
    ratchets::check(root, &sources, &mut problems)?;
    independence::check(root, &mut problems)?;
    releases::check(root, full, &mut problems)?;
    let found = crate::markers::find(root)?;
    problems.extend(
        found
            .iter()
            .map(|line| format!("{line} (a merge conflict marker)")),
    );
    if !problems.is_empty() {
        bail!(
            "the coding standards are broken (docs/design/coding-standards.md):\n  {}",
            problems.join("\n  ")
        );
    }
    Ok(())
}

/// Git in `root`, also from a hook, which names its own repository in the environment.
pub(crate) fn git(root: &Path) -> Command {
    let mut command = Command::new("git");
    command.arg("-C").arg(root);
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        command.env_remove(name);
    }
    command
}

/// What git prints in `root`, or `None` when it fails.
fn git_text(root: &Path, args: &[&str]) -> Result<Option<String>> {
    let output = git(root).args(args).output()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    Ok(output.status.success().then_some(text))
}

/// Reads and parses one manifest.
fn read(path: &Path) -> Result<Table> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}
