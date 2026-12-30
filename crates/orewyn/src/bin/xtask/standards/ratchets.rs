//! A ratchet pins how often a rule is broken in each folder, in `ratchets.toml`.
//! The count may only fall, so a rule starts at today's count and no new breach
//! gets in ([ADR-3261](../../../../../../docs/adr/ADR-3261-ratchets-pin-counts-that-only-fall.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use proc_macro2::TokenStream;

use super::git_text as git;
use super::sources::Source;

mod commands;
mod count;
#[cfg(test)]
mod tests;

/// The file with the pins, at the root.
const FILE: &str = "ratchets.toml";

/// The ratchet of built-in commands, which counts in tests alone.
const BUILTIN: &str = "builtin-commands";

/// How a ratchet counts the tokens of one file.
type Count = fn(TokenStream) -> usize;

/// Each ratchet: its table in [`FILE`] and how it counts one file.
const RATCHETS: [(&str, Count); 4] = [
    ("unsafe", count::unsafe_code),
    ("allow", count::allows),
    ("dropped-errors", count::dropped_errors),
    (BUILTIN, commands::uses),
];

/// A number for each folder.
type Counts = BTreeMap<String, usize>;
/// The folders of each ratchet.
type Ratchets = BTreeMap<String, Counts>;

/// Reports each folder whose count differs from its pin, and each ratchet whose
/// pins grew since the branch left `origin/main`.
pub(super) fn check(root: &Path, sources: &[Source], problems: &mut Vec<String>) -> Result<()> {
    let text = fs::read_to_string(root.join(FILE)).with_context(|| format!("reading {FILE}"))?;
    let pins = parse(&text)?;
    compare(&counts(sources)?, &pins, problems);
    if let Some((base, before)) = on_main(root)? {
        let before = parse(&before)?;
        // Reading the code of main takes a while, so only a pin that rose does it.
        if !rises(&before, &Ratchets::new(), &pins).is_empty() {
            let code = code_of(root, &base, sources)?;
            problems.extend(rises(&before, &code, &pins));
        }
    }
    Ok(())
}

/// The pins of the text of [`FILE`].
fn parse(text: &str) -> Result<Ratchets> {
    toml::from_str(text).with_context(|| format!("parsing {FILE}"))
}

/// The commit where the branch left `origin/main` and its [`FILE`], or `None`
/// when there is no such file to compare with.
fn on_main(root: &Path) -> Result<Option<(String, String)>> {
    let Some(base) = git(root, &["merge-base", "origin/main", "HEAD"])? else {
        return Ok(None);
    };
    let base = base.trim();
    let pins = git(root, &["show", &format!("{base}:{FILE}")])?;
    Ok(pins.map(|pins| (base.to_owned(), pins)))
}

/// What the ratchets count in the code of `base`: the files that the branch left
/// alone, and the old text of the others.
fn code_of(root: &Path, base: &str, sources: &[Source]) -> Result<Ratchets> {
    let diff = ["diff", "--name-only", "--no-renames", base, "--", "*.rs"];
    let new = ["ls-files", "--others", "--exclude-standard", "--", "*.rs"];
    let mut changed = git(root, &diff)?.unwrap_or_default();
    changed.push_str(&git(root, &new)?.unwrap_or_default());
    let changed: BTreeSet<&str> = changed.lines().collect();
    let mut old = Vec::new();
    for path in &changed {
        // A file that the branch added has no old text.
        if let Some(text) = git(root, &["show", &format!("{base}:{path}")])? {
            let path = (*path).to_owned();
            old.push(Source { path, text });
        }
    }
    let kept = sources
        .iter()
        .filter(|s| !changed.contains(s.path.as_str()));
    counts(kept.chain(&old))
}

/// The folder that a file is counted in: its crate, or its folder below `test`.
fn scope(path: &str) -> String {
    let depth = if path.starts_with("crates/") || path.starts_with("test/") {
        2
    } else {
        1
    };
    path.split('/').take(depth).collect::<Vec<_>>().join("/")
}

/// What every ratchet counts in the hand-written files.
fn counts<'a>(sources: impl IntoIterator<Item = &'a Source>) -> Result<Ratchets> {
    let mut found: Ratchets = RATCHETS
        .iter()
        .map(|(name, _)| ((*name).to_owned(), Counts::new()))
        .collect();
    for source in sources.into_iter().filter(|s| s.is_hand_written()) {
        let tokens: TokenStream = source
            .text
            .parse()
            .map_err(|error| anyhow::anyhow!("parsing {}: {error}", source.path))?;
        for (name, count) in RATCHETS {
            if name == BUILTIN && !commands::arranges_tests(&source.path) {
                continue;
            }
            let n = count(tokens.clone());
            if n > 0 {
                let folders = found.entry(name.to_owned()).or_default();
                *folders.entry(scope(&source.path)).or_default() += n;
            }
        }
    }
    Ok(found)
}

/// Reports each folder whose count is not its pin. A folder without a pin has a
/// pin of zero.
fn compare(found: &Ratchets, pins: &Ratchets, problems: &mut Vec<String>) {
    for name in pins.keys().filter(|name| !found.contains_key(*name)) {
        problems.push(format!("{FILE}: there is no ratchet [{name}]: remove it"));
    }
    for (name, folders) in found {
        let Some(pinned) = pins.get(name) else {
            problems.push(format!("{FILE}: add the table [{name}]"));
            continue;
        };
        let all: BTreeSet<&String> = folders.keys().chain(pinned.keys()).collect();
        for folder in all {
            let count = folders.get(folder).copied().unwrap_or_default();
            let pin = pinned.get(folder).copied().unwrap_or_default();
            if count > pin {
                problems.push(format!(
                    "{FILE}: [{name}] \"{folder}\" has {count}, above its pin of {pin}: \
                     remove the new ones"
                ));
            } else if count < pin {
                let change = if count == 0 {
                    "remove its line".to_owned()
                } else {
                    format!("lower the pin to {count}")
                };
                problems.push(format!(
                    "{FILE}: [{name}] \"{folder}\" has {count}, below its pin of {pin}: {change}"
                ));
            }
        }
    }
}

/// Each ratchet whose pins add up to more than on main. One pin may rise when as
/// much leaves another, so that code can move between crates. Pins may also rise
/// to what `code`, that of main, already has: merges side by side can leave main
/// above its pins. A ratchet that main does not have starts where it likes.
fn rises(before: &Ratchets, code: &Ratchets, pins: &Ratchets) -> Vec<String> {
    let total = |folders: &Counts| folders.values().sum::<usize>();
    let mut problems = Vec::new();
    for (name, folders) in pins {
        let Some(old) = before.get(name) else {
            continue;
        };
        let was = total(old).max(code.get(name).map_or(0, total));
        let is = total(folders);
        if is > was {
            problems.push(format!(
                "{FILE}: the pins of [{name}] add up to {is}, and to {was} on main: a pin \
                 never rises"
            ));
        }
    }
    problems
}
