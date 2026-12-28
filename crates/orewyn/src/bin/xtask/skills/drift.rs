//! Check 5: `sources.toml` lists the files a skill teaches from. A branch that changes one of
//! them must change the skill's folder too: the skill itself, or the note that
//! `--accept` writes to say that someone read the skill against the change.
//!
//! Nothing that two branches both write is committed, so the check cannot cause a merge
//! conflict ([ADR-2566](../../../../../../docs/adr/ADR-2566-a-skill-review-is-a-note-of-its-branch.md)).

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use orewyn::model::hash_bytes;

use super::glob;
use super::skill::Skill;
use crate::workspace::git;

/// The folder of a skill that holds its review notes, one for each branch.
const NOTES: &str = "reviews";

/// Where the branch left `origin/main`, and what has changed since.
pub struct Changes {
    base: String,
    pub files: Vec<String>,
}

impl Changes {
    /// Uncommitted and new files included. `None` where there is no `origin/main`.
    pub fn since_main(root: &Path) -> Result<Option<Self>> {
        let Ok(base) = git(root, &["merge-base", "origin/main", "HEAD"]) else {
            return Ok(None);
        };
        let base = base.trim().to_owned();
        let mut listed = git(root, &["diff", "--name-only", "--no-renames", &base])?;
        listed.push_str(&git(root, &["ls-files", "--others", "--exclude-standard"])?);
        let files = listed.lines().map(str::to_owned).collect();
        Ok(Some(Self { base, files }))
    }
}

/// The files that the skill teaches from.
fn patterns(skill: &Skill) -> Result<Vec<String>> {
    let path = skill.dir.join("sources.toml");
    let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let doc: toml::Table =
        toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    Ok(doc
        .get("sources")
        .and_then(toml::Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(toml::Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default())
}

/// The changed files that are sources of the skill, removed ones included.
fn changed_sources<'a>(patterns: &[String], files: &'a [String]) -> Vec<&'a str> {
    files
        .iter()
        .filter(|f| patterns.iter().any(|p| glob::matches_path(p, f)))
        .map(String::as_str)
        .collect()
}

/// Without `changes` only the patterns are checked.
pub fn check(root: &Path, skill: &Skill, changes: Option<&Changes>, problems: &mut Vec<String>) {
    let name = &skill.name;
    let patterns = match patterns(skill) {
        Ok(p) => p,
        Err(e) => {
            problems.push(format!("skills/{name}/sources.toml: {e:#}"));
            return;
        }
    };
    for pattern in &patterns {
        if glob::expand(root, pattern).is_empty() {
            problems.push(format!(
                "skills/{name}/sources.toml: `{pattern}` matches no file; fix the pattern"
            ));
        }
    }
    let Some(changes) = changes else { return };
    let own = format!("skills/{name}/");
    if changes.files.iter().any(|f| f.starts_with(&own)) {
        return;
    }
    let drifted = changed_sources(&patterns, &changes.files);
    if !drifted.is_empty() {
        problems.push(format!(
            "skills/{name}: its sources changed: {}. Read the skill against the change, update it, \
             then run `cargo xtask skills --accept {name}`",
            drifted.join(", ")
        ));
    }
}

/// Writes the note of `branch`: the changed sources and their hashes, so that a later change
/// makes a new note. Removes the notes that are on main already.
pub fn accept(root: &Path, skill: &Skill, changes: &Changes, branch: &str) -> Result<()> {
    let drifted = changed_sources(&patterns(skill)?, &changes.files);
    if drifted.is_empty() {
        bail!("no source of {} differs from origin/main", skill.name);
    }
    let dir = skill.dir.join(NOTES);
    fs::create_dir_all(&dir)?;
    let merged = format!("skills/{}/{NOTES}/", skill.name);
    let note: String = branch
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    for path in git(root, &["ls-tree", "--name-only", &changes.base, &merged])?.lines() {
        if path != format!("{merged}{note}") {
            let _ = fs::remove_file(root.join(path));
        }
    }
    let mut out = String::new();
    for file in &drifted {
        match fs::read(root.join(file)) {
            Ok(bytes) => writeln!(out, "{file} {:016x}", hash_bytes(&bytes))?,
            Err(_) => writeln!(out, "{file} removed")?,
        }
    }
    fs::write(dir.join(note), out)?;
    eprintln!("accepted {} ({} changed files)", skill.name, drifted.len());
    Ok(())
}

/// The branch that names the note.
pub fn branch(root: &Path) -> Result<String> {
    Ok(git(root, &["rev-parse", "--abbrev-ref", "HEAD"])?
        .trim()
        .to_owned())
}
