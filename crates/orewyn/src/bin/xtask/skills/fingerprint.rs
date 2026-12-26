//! Check 5: `sources.toml` lists the files a skill teaches from and the hash of each.
//! A source that changed while its hash did not fails the check, with the skill, the files
//! and the command that records that someone read the skill against the change.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use orewyn::model::hash_bytes;

use super::glob;
use super::skill::Skill;

/// What `sources.toml` holds.
pub struct Sources {
    pub patterns: Vec<String>,
    pub recorded: BTreeMap<String, String>,
}

pub fn read(skill: &Skill) -> Result<Sources> {
    let path = skill.dir.join("sources.toml");
    let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    parse(&text).with_context(|| format!("parsing {}", path.display()))
}

/// What stands above `[fingerprint]`: the patterns and the comments.
fn head(text: &str) -> &str {
    text.split("\n[fingerprint]")
        .next()
        .unwrap_or_default()
        .trim_end()
}

fn parse(text: &str) -> Result<Sources> {
    let doc: toml::Table = toml::from_str(text)?;
    let patterns = doc
        .get("sources")
        .and_then(toml::Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(toml::Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    let recorded = doc
        .get("fingerprint")
        .and_then(toml::Value::as_table)
        .map(|t| {
            t.iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                .collect()
        })
        .unwrap_or_default();
    Ok(Sources { patterns, recorded })
}

/// The current hash of each file that the patterns match.
pub fn current(root: &Path, patterns: &[String]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for pattern in patterns {
        for file in glob::expand(root, pattern) {
            if let Ok(bytes) = fs::read(root.join(&file)) {
                out.insert(file, format!("{:016x}", hash_bytes(&bytes)));
            }
        }
    }
    out
}

pub fn check(root: &Path, skill: &Skill, problems: &mut Vec<String>) {
    let sources = match read(skill) {
        Ok(s) => s,
        Err(e) => {
            problems.push(format!("skills/{}/sources.toml: {e:#}", skill.name));
            return;
        }
    };
    for pattern in &sources.patterns {
        if glob::expand(root, pattern).is_empty() {
            problems.push(format!(
                "skills/{}/sources.toml: `{pattern}` matches no file; fix the pattern",
                skill.name
            ));
        }
    }
    let now = current(root, &sources.patterns);
    let mut changed: Vec<String> = Vec::new();
    for (file, hash) in &now {
        match sources.recorded.get(file) {
            None => changed.push(format!("{file} (new)")),
            Some(old) if old != hash => changed.push(file.clone()),
            Some(_) => {}
        }
    }
    changed.extend(
        sources
            .recorded
            .keys()
            .filter(|f| !now.contains_key(*f))
            .map(|f| format!("{f} (gone)")),
    );
    if !changed.is_empty() {
        problems.push(format!(
            "skills/{name}: its sources changed: {}. Read the skill against the change, update it, \
             then run `cargo xtask skills --accept {name}`",
            changed.join(", "),
            name = skill.name
        ));
    }
}

/// Writes the current hashes into `sources.toml`; the patterns and the comments stay.
pub fn accept(root: &Path, skill: &Skill) -> Result<()> {
    let path: PathBuf = skill.dir.join("sources.toml");
    let text = fs::read_to_string(&path)?;
    // The hashes are written anew, so a merge conflict among them does no harm.
    let head = head(&text);
    let sources = parse(head).with_context(|| format!("parsing {}", path.display()))?;
    let now = current(root, &sources.patterns);
    let mut out = format!("{head}\n\n[fingerprint]\n");
    for (file, hash) in &now {
        let _ = writeln!(out, "{file:?} = \"{hash}\"");
    }
    fs::write(&path, out)?;
    if now.is_empty() {
        bail!("{} lists no source files", path.display());
    }
    eprintln!("accepted {} ({} files)", skill.name, now.len());
    Ok(())
}
