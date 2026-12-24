//! Checks 6 and 7: each example builds and passes `cargo orewyn test`; `cargo orewyn new`
//! installs the skills with working links and pinned doc links. Both build real crates, so
//! `cargo xtask check --fast` skips them.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};

use crate::{cargo_orewyn, workspace_root};

pub fn run() -> Result<()> {
    let root = workspace_root();
    cargo_orewyn::build(&root)?;
    for skill in sorted(&root.join("skills"))? {
        let examples = skill.join("examples");
        for example in sorted(&examples).unwrap_or_default() {
            eprintln!(
                "check: skill example {}",
                example.strip_prefix(&root)?.display()
            );
            let out = cargo_orewyn::run(&root, &example, &["test"])?;
            ensure!(
                out.status.success(),
                "the example {} does not pass `cargo orewyn test`:\n{}",
                example.display(),
                cargo_orewyn::text(&out)
            );
        }
    }
    install(&root)
}

fn install(root: &Path) -> Result<()> {
    eprintln!("check: cargo orewyn new installs the skills");
    let work = root.join("target/skills-install");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work)?;
    let out = cargo_orewyn::run(
        root,
        &work,
        &["new", "installed", "--template", "extension"],
    )?;
    ensure!(
        out.status.success(),
        "cargo orewyn new failed:\n{}",
        cargo_orewyn::text(&out)
    );
    let krate = work.join("installed");
    let mut problems = Vec::new();
    for dir in sorted(&root.join("skills"))? {
        let name = dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let maintain = name == "orewyn-skills-maintain";
        for folder in [".claude/skills", ".agent/skills"] {
            let link = krate.join(folder).join(&name);
            if maintain == link.exists() {
                problems.push(format!(
                    "{folder}/{name}: {}",
                    if maintain {
                        "must not be installed"
                    } else {
                        "missing or dangling"
                    }
                ));
            }
        }
        if !maintain && !krate.join("skills").join(&name).join("SKILL.md").exists() {
            problems.push(format!("skills/{name}/SKILL.md is not installed"));
        }
    }
    let rev = fs::read_to_string(krate.join("skills/.orewyn-rev")).unwrap_or_default();
    if rev.trim().is_empty() {
        problems.push("skills/.orewyn-rev is missing".to_owned());
    }
    let text_of =
        fs::read_to_string(krate.join("skills/orewyn-extension/SKILL.md")).unwrap_or_default();
    if text_of.contains("](../../docs/") || !text_of.contains(&format!("blob/{}/docs/", rev.trim()))
    {
        problems.push(
            "skills/orewyn-extension/SKILL.md: doc links are not pinned to the rev of .orewyn-rev"
                .to_owned(),
        );
    }
    let out = cargo_orewyn::run(root, &work, &["new", "bare", "--no-skills"])?;
    ensure!(out.status.success(), "cargo orewyn new --no-skills failed");
    if work.join("bare/skills").exists() {
        problems.push("--no-skills still installed skills".to_owned());
    }
    if !problems.is_empty() {
        bail!(
            "cargo orewyn new does not install the skills right:\n  {}",
            problems.join("\n  ")
        );
    }
    Ok(())
}

fn sorted(dir: &Path) -> Result<Vec<std::path::PathBuf>> {
    let mut out: Vec<_> = fs::read_dir(dir)
        .with_context(|| dir.display().to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    out.sort();
    Ok(out)
}
