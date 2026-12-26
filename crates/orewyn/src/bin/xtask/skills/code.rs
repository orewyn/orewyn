//! Check 3 and the compile half of check 2: Rust blocks, `orewyn::` paths and manifest blocks.
//!
//! A `rust` block holds items and compiles in a module with `use orewyn::prelude::*;`. A
//! `rust,fn` block holds statements. A `rust,ignore` block quotes a file of an example
//! (`// <path>` first), which check 6 builds. A `toml manifest` block parses with
//! `orewyn-plugin`.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result};

use super::names::{Known, orewyn_paths};
use super::skill::Skill;

/// Where a line of the generated file came from: `(skill, file, line)`.
type Origin = (String, String, usize);

/// The generated Rust file, with the origin of each line.
#[derive(Default)]
struct Out {
    source: String,
    origins: Vec<Origin>,
}

impl Out {
    fn line(&mut self, text: &str, skill: &str, file: &str, line: usize) {
        self.source.push_str(text);
        self.source.push('\n');
        self.origins.push((skill.to_owned(), file.to_owned(), line));
    }
}

pub fn check(
    root: &Path,
    work: &Path,
    skills: &[Skill],
    known: &Known,
    problems: &mut Vec<String>,
) -> Result<()> {
    let mut out = Out::default();
    out.line(
        "#![allow(unused, clippy::all, clippy::pedantic)]",
        "",
        "",
        0,
    );
    let mut paths: BTreeSet<(String, String, usize, String)> = BTreeSet::new();
    for skill in skills {
        for (file, text) in &skill.docs {
            for (i, line) in text.lines().enumerate() {
                for path in orewyn_paths(line) {
                    paths.insert((skill.name.clone(), file.clone(), i + 1, path));
                }
            }
        }
        blocks(skill, &mut out, problems, root);
    }
    for (skill, file, line, path) in &paths {
        let segments: Vec<&str> = path.split("::").collect();
        let helper = segments.len() == 2 && known.attributes.contains(segments[1]);
        if segments.len() < 2 || helper {
            continue;
        }
        out.line(&format!("use {path} as _;"), skill, file, *line);
    }
    compile(root, work, &out, problems)
}

fn blocks(skill: &Skill, out: &mut Out, problems: &mut Vec<String>, root: &Path) {
    let at = |file: &str, line: usize| format!("skills/{}/{file}:{line}", skill.name);
    for (n, block) in skill.blocks().iter().enumerate() {
        let info: Vec<&str> = block
            .info
            .split([',', ' '])
            .filter(|s| !s.is_empty())
            .collect();
        let text = block.lines.join("\n");
        let (name, file, line) = (skill.name.as_str(), block.file.as_str(), block.line);
        match info.as_slice() {
            ["toml", "manifest"] => manifest(&text, &at(file, line), problems),
            ["rust"] | ["rust", "fn"] => {
                let wrap = info.len() == 2;
                out.line(
                    &format!("mod snippet_{}_{n} {{", name.replace('-', "_")),
                    name,
                    file,
                    line,
                );
                out.line(
                    "#[allow(unused_imports)] use orewyn::prelude::*;",
                    name,
                    file,
                    line,
                );
                if wrap {
                    out.line("fn snippet() {", name, file, line);
                }
                for (k, l) in block.lines.iter().enumerate() {
                    out.line(l, name, file, line + 1 + k);
                }
                if wrap {
                    out.line("}", name, file, line);
                }
                out.line("}", name, file, line);
            }
            ["rust", "ignore"] => quoted(root, skill, block, &at(file, line), problems),
            ["rust", ..] => problems.push(format!(
                "{}: a Rust block is `rust`, `rust,fn` or `rust,ignore`, not `{}`",
                at(file, line),
                block.info
            )),
            _ => {}
        }
    }
}

fn manifest(text: &str, at: &str, problems: &mut Vec<String>) {
    let parsed = if text.contains("[[plugin]]") {
        orewyn::plugin::documents_from_orewyn_toml(text)
            .map_err(|e| e.to_string())
            .and_then(|docs| {
                orewyn::plugin::manifests_from_section(docs.as_bytes())
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            })
    } else {
        orewyn::plugin::Manifest::parse(text)
            .map(|_| ())
            .map_err(|e| e.to_string())
    };
    if let Err(e) = parsed {
        problems.push(format!(
            "{at}: the manifest block does not parse: {e}; fix the key or the value"
        ));
    }
}

/// A `rust,ignore` block starts with `// <path>`; every other line is in that file.
fn quoted(
    root: &Path,
    skill: &Skill,
    block: &super::skill::Block,
    at: &str,
    problems: &mut Vec<String>,
) {
    let Some(path) = block.lines.first().and_then(|l| l.strip_prefix("// ")) else {
        problems.push(format!(
            "{at}: a rust,ignore block must start with `// <file of the example>`"
        ));
        return;
    };
    let file = skill.dir.join(path.trim());
    let Ok(source) =
        fs::read_to_string(&file).or_else(|_| fs::read_to_string(root.join(path.trim())))
    else {
        problems.push(format!("{at}: {path} does not exist"));
        return;
    };
    for line in block
        .lines
        .iter()
        .skip(1)
        .filter(|l| !l.trim().is_empty() && !l.contains("..."))
    {
        if !source.contains(line.trim()) {
            problems.push(format!(
                "{at}: `{}` is not in {path}; quote the example word for word",
                line.trim()
            ));
        }
    }
}

/// The package name of the scratch crate in `dir`. Work folders share one target folder, and
/// Cargo takes two root packages of the same name as one: it then reports the other folder's
/// cached result as this one's.
pub(super) fn package_name(dir: &Path) -> String {
    let folder = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    folder.replace(|c: char| !c.is_ascii_alphanumeric(), "-")
}

/// Writes the package that holds the blocks, named after its folder: all work folders share
/// one target folder, where packages with one name share one freshness record.
fn write_project(root: &Path, dir: &Path, source: &str) -> Result<()> {
    fs::create_dir_all(dir.join("src"))?;
    fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"{}\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n\n\
             [workspace]\n\n[dependencies]\norewyn = {{ package = \"orewyn-sdk\", path = \"{}\", default-features = false, features = [\"stateful-world-plugin\", \"test\"] }}\n",
            package_name(dir),
            root.join("crates/orewyn-sdk").display()
        ),
    )?;
    let _ = fs::copy(root.join("Cargo.lock"), dir.join("Cargo.lock"));
    fs::write(dir.join("src/lib.rs"), source)?;
    Ok(())
}

fn compile(root: &Path, dir: &Path, src: &Out, problems: &mut Vec<String>) -> Result<()> {
    write_project(root, dir, &src.source)?;
    cargo_check(root, dir, src, problems)
}

fn cargo_check(root: &Path, dir: &Path, src: &Out, problems: &mut Vec<String>) -> Result<()> {
    let out = Command::new(env!("CARGO"))
        .current_dir(dir)
        .args(["check", "--quiet", "--message-format", "short"])
        .env("CARGO_TARGET_DIR", root.join("target/skills-check-target"))
        .output()
        .context("running cargo check for the skills")?;
    if out.status.success() {
        return Ok(());
    }
    for line in String::from_utf8_lossy(&out.stderr).lines() {
        let Some(rest) = line.strip_prefix("src/lib.rs:") else {
            continue;
        };
        let mut parts = rest.splitn(3, ':');
        let n: usize = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
        let message = parts.nth(1).unwrap_or_default().trim();
        let (skill, file, md) = src
            .origins
            .get(n.saturating_sub(1))
            .cloned()
            .unwrap_or_default();
        problems.push(format!(
            "skills/{skill}/{file}:{md}: {message}; fix the name or the code (the SDK is in crates/orewyn-sdk)"
        ));
    }
    if problems.is_empty() {
        problems.push(format!(
            "the skills did not compile:\n{}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
