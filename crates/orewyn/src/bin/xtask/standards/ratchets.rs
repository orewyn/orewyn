//! A ratchet counts how often a rule is broken. A change may not raise the total
//! above that of the code where its branch left `origin/main`, so no count is
//! stored ([ADR-3458](../../../../../../docs/adr/ADR-3458-ratchets-compare-counts-with-main.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result};
use proc_macro2::TokenStream;

use super::git_text as git;
use super::sources::Source;

mod commands;
mod count;
#[cfg(test)]
mod tests;

/// The ratchet of built-in commands, which counts in tests alone.
const BUILTIN: &str = "builtin-commands";

/// How a ratchet counts the tokens of one file.
type Count = fn(TokenStream) -> usize;

/// Each ratchet: its name and how it counts one file.
const RATCHETS: [(&str, Count); 4] = [
    ("unsafe", count::unsafe_code),
    ("allow", count::allows),
    ("dropped-errors", count::dropped_errors),
    (BUILTIN, commands::uses),
];

/// What each ratchet counts in each file that has any, in the order of [`RATCHETS`].
type Counts = BTreeMap<String, [usize; RATCHETS.len()]>;

/// Reports each ratchet whose total is higher than where the branch left
/// `origin/main`. Without such a commit there is nothing to compare with.
pub(super) fn check(root: &Path, sources: &[Source], problems: &mut Vec<String>) -> Result<()> {
    let now = counts(sources)?;
    let Some(base) = git(root, &["merge-base", "origin/main", "HEAD"])? else {
        return Ok(());
    };
    let before = counts_at(root, base.trim(), &now)?;
    compare(&before, &now, problems);
    Ok(())
}

/// The counts of the code of `base`: those of `now` for the files that the branch
/// left alone, and those of the old text of the others.
fn counts_at(root: &Path, base: &str, now: &Counts) -> Result<Counts> {
    let diff = ["diff", "--name-status", "--no-renames", base, "--", "*.rs"];
    let diff = git(root, &diff)?.context("git diff failed")?;
    let new = ["ls-files", "--others", "--exclude-standard", "--", "*.rs"];
    let new = git(root, &new)?.context("git ls-files failed")?;
    let mut changed: BTreeSet<&str> = new.lines().collect();
    let mut old = Vec::new();
    for (status, path) in diff.lines().filter_map(|line| line.split_once('\t')) {
        changed.insert(path);
        // A file that the branch added has no old text. Every other one has, and
        // a text that git cannot read must not count as empty.
        if status != "A" {
            let text = git(root, &["show", &format!("{base}:{path}")])?
                .with_context(|| format!("git cannot read {path} of {base}"))?;
            let path = path.to_owned();
            old.push(Source { path, text });
        }
    }
    let mut before = now.clone();
    before.retain(|path, _| !changed.contains(path.as_str()));
    before.extend(counts(&old)?);
    Ok(before)
}

/// What every ratchet counts in the hand-written files.
fn counts(sources: &[Source]) -> Result<Counts> {
    let mut found = Counts::new();
    for source in sources.iter().filter(|s| s.is_hand_written()) {
        let tokens: TokenStream = source
            .text
            .parse()
            .map_err(|error| anyhow::anyhow!("parsing {}: {error}", source.path))?;
        let file = RATCHETS.map(|(name, count)| {
            if name == BUILTIN && !commands::arranges_tests(&source.path) {
                0
            } else {
                count(tokens.clone())
            }
        });
        if file != [0; RATCHETS.len()] {
            found.insert(source.path.clone(), file);
        }
    }
    Ok(found)
}

/// Reports each ratchet whose total rose, with the files whose count rose. Code
/// may move between files, which leaves the total alone.
fn compare(before: &Counts, now: &Counts, problems: &mut Vec<String>) {
    for (index, (name, _)) in RATCHETS.iter().enumerate() {
        let of = |file: &[usize; RATCHETS.len()]| file.get(index).copied().unwrap_or_default();
        let total = |counts: &Counts| counts.values().map(of).sum::<usize>();
        let (was, is) = (total(before), total(now));
        if is <= was {
            continue;
        }
        let mut rose = Vec::new();
        for (path, file) in now {
            let old = before.get(path).map_or(0, of);
            if of(file) > old {
                rose.push(format!("{path} ({old} to {})", of(file)));
            }
        }
        problems.push(format!(
            "ratchet {name}: {is} uses, and {was} where the branch left main: remove the new \
             ones. Rose in {}",
            rose.join(", ")
        ));
    }
}
