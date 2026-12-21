//! Checks 6 and 7: each example builds and passes `cargo loam test`; `cargo loam new`
//! installs the skills with working links and pinned doc links. Both build real crates, so
//! `cargo xtask check --fast` skips them.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use anyhow::{Context, Result, bail, ensure};

use crate::workspace_root;

pub fn run() -> Result<()> {
    let root = workspace_root();
    let status = Command::new(env!("CARGO"))
        .current_dir(&root)
        .args(["build", "--quiet", "-p", "cargo-loam"])
        .status()?;
    ensure!(status.success(), "building cargo-loam failed");
    for skill in sorted(&root.join("skills"))? {
        let examples = skill.join("examples");
        for example in sorted(&examples).unwrap_or_default() {
            eprintln!(
                "check: skill example {}",
                example.strip_prefix(&root)?.display()
            );
            let out = loam(&root, &example, &["test"])?;
            ensure!(
                out.status.success(),
                "the example {} does not pass `cargo loam test`:\n{}",
                example.display(),
                text(&out)
            );
        }
    }
    install(&root)
}

fn install(root: &Path) -> Result<()> {
    eprintln!("check: cargo loam new installs the skills");
    let work = root.join("target/skills-install");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work)?;
    let out = loam(
        root,
        &work,
        &["new", "installed", "--template", "extension"],
    )?;
    ensure!(
        out.status.success(),
        "cargo loam new failed:\n{}",
        text(&out)
    );
    let krate = work.join("installed");
    let mut problems = Vec::new();
    for dir in sorted(&root.join("skills"))? {
        let name = dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let maintain = name == "loam-skills-maintain";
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
    let rev = fs::read_to_string(krate.join("skills/.loam-rev")).unwrap_or_default();
    if rev.trim().is_empty() {
        problems.push("skills/.loam-rev is missing".to_owned());
    }
    let text_of =
        fs::read_to_string(krate.join("skills/loam-extension/SKILL.md")).unwrap_or_default();
    if text_of.contains("](../../docs/") || !text_of.contains(&format!("blob/{}/docs/", rev.trim()))
    {
        problems.push(
            "skills/loam-extension/SKILL.md: doc links are not pinned to the rev of .loam-rev"
                .to_owned(),
        );
    }
    let out = loam(root, &work, &["new", "bare", "--no-skills"])?;
    ensure!(out.status.success(), "cargo loam new --no-skills failed");
    if work.join("bare/skills").exists() {
        problems.push("--no-skills still installed skills".to_owned());
    }
    if !problems.is_empty() {
        bail!(
            "cargo loam new does not install the skills right:\n  {}",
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

fn loam(root: &Path, dir: &Path, args: &[&str]) -> Result<Output> {
    Command::new(root.join("target/debug/cargo-loam"))
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", root.join("target/templates-target"))
        .arg("loam")
        .args(args)
        .output()
        .with_context(|| format!("running cargo loam {}", args.join(" ")))
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}
