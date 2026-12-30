//! Time comes from the clock that a test controls, `orewyn_model::clock`
//! ([ADR-3265](../../../../../../docs/adr/ADR-3265-time-comes-from-a-clock-that-tests-control.md)).
//!
//! [`calls`] finds the direct reads of the time and the direct sleeps. A file or a folder
//! that needs them is in `clock/allowed`, with the reason. The ones that main had when the
//! rule came are in the files of `clock/old/`, one for each crate.

use std::fs;
use std::path::Path;

use anyhow::Result;

use super::counts::Ratchet;
use super::sources::Source;

mod calls;
#[cfg(test)]
mod tests;

/// The list of what may call the time directly.
const ALLOWED: &str = "crates/orewyn/src/bin/xtask/standards/clock/allowed";

const RULE: Ratchet = Ratchet {
    old: "crates/orewyn/src/bin/xtask/standards/clock/old",
    what: "direct calls to the time",
    instead: "take the time from a `Clock` (`orewyn_model::clock`), so that a test can move it",
    find: |_, text| calls::lines(text),
};

/// Reports the direct calls that are neither allowed nor in the lists.
pub(super) fn check(root: &Path, sources: &[Source], problems: &mut Vec<String>) -> Result<()> {
    let text = fs::read_to_string(root.join(ALLOWED))?;
    let allowed = allowed(&text, problems);
    for (entry, _) in &allowed {
        if !sources.iter().any(|source| covers(entry, &source.path)) {
            problems.push(format!("{ALLOWED}: no file is {entry}: remove the line"));
        }
    }
    let ruled = sources.iter().filter(|source| {
        source.path.starts_with("crates/")
            && source.is_hand_written()
            && !allowed.iter().any(|(entry, _)| covers(entry, &source.path))
    });
    RULE.check(root, ruled, problems)
}

/// The entries of the allow list, `<path or folder/> <reason>`. A line that starts with `#`
/// is a comment.
fn allowed<'a>(text: &'a str, problems: &mut Vec<String>) -> Vec<(&'a str, &'a str)> {
    let mut entries = Vec::new();
    let lines = text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    for line in lines {
        match line.split_once(' ') {
            Some((entry, reason)) if !reason.trim().is_empty() => entries.push((entry, reason)),
            _ => problems.push(format!("{ALLOWED}: `{line}` gives no reason")),
        }
    }
    entries
}

/// Whether `entry` names the file or a folder above it.
fn covers(entry: &str, path: &str) -> bool {
    path == entry || (entry.ends_with('/') && path.starts_with(entry))
}
