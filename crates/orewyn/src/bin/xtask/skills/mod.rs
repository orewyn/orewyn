//! `cargo xtask skills [--accept <name>]`: the drift check of the agent skills in `skills/`
//! ([ADR-0079](../../../docs/adr/ADR-0079-the-skills-drift-check.md)).
//!
//! Checks 1 to 5: layout, names, code, coverage, fingerprints. Checks 6 and 7 (the examples
//! and the install) build real crates; `cargo xtask check` runs them in `examples`.

mod code;
mod coverage;
mod drift;
pub mod eval;
pub mod examples;
mod glob;
mod layout;
mod names;
mod skill;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fs;

use anyhow::{Context, Result, bail};

use crate::workspace_root;

pub fn run(args: &[String]) -> Result<()> {
    let root = workspace_root();
    let skills = skill::load_all(&root)?;
    if let Some(at) = args.iter().position(|a| a == "--accept") {
        let Some(name) = args.get(at + 1) else {
            bail!("usage: cargo xtask skills --accept <name>")
        };
        let Some(found) = skills.iter().find(|s| &s.name == name) else {
            bail!("no skill {name:?} in skills/")
        };
        let changes = drift::Changes::since_main(&root)?
            .context("--accept needs origin/main; run `git fetch origin main`")?;
        return drift::accept(&root, found, &changes, &drift::branch(&root)?);
    }
    check(&root, &skills)
}

fn check(root: &std::path::Path, skills: &[skill::Skill]) -> Result<()> {
    eprintln!("check: skills (layout, names, code, coverage, drift)");
    let mut problems = Vec::new();
    layout::check(root, skills, &mut problems);
    let known = names::Known::read(root);
    let changes = drift::Changes::since_main(root)?;
    if changes.is_none() {
        eprintln!("check: no origin/main to compare with, so no drift check");
    }
    for s in skills {
        let own = example_ids(&s.dir.join("examples"));
        names::check(root, s, &known, &own, &mut problems);
        drift::check(root, s, changes.as_ref(), &mut problems);
    }
    // Compile only when the cheap checks found nothing: one error at a time reads better.
    if problems.is_empty() {
        let work = root.join("target/skills-check");
        code::check(root, &work, skills, &known, &mut problems)?;
    }
    let commands: Vec<String> = known.commands.iter().cloned().collect();
    coverage::check(root, skills, &commands, &mut problems);
    if problems.is_empty() {
        return Ok(());
    }
    bail!("the skills have problems:\n  {}", problems.join("\n  "))
}

/// The contract and event IDs that an example defines in its WIT or manifests.
fn example_ids(dir: &std::path::Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(example_ids(&path));
        } else {
            let text = fs::read_to_string(&path).unwrap_or_default();
            match path.extension().and_then(|e| e.to_str()) {
                Some("wit") => out.extend(names::interfaces(&text)),
                Some("toml") => {
                    for part in text.split('"').skip(1).step_by(2) {
                        if part.contains(':') && part.contains('/') {
                            out.insert(part.to_owned());
                        }
                    }
                }
                _ => {}
            }
        }
    }
    out
}
