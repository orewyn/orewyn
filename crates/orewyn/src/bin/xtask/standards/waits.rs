//! A test waits for what must happen, never for a fixed time, because a busy machine answers
//! later than any window
//! ([ADR-3032](../../../../../../docs/adr/ADR-3032-the-check-refuses-fixed-waits-in-tests.md)).
//!
//! [`functions`] finds the fixed waits that an assertion relies on. The ones that main had when the
//! rule came are in the files of `waits/old/`, by file and count. Each file there is the part
//! of one issue, so that two pull requests that shorten the list never touch the same file.

use std::path::Path;

use anyhow::Result;

use super::counts::Ratchet;
use super::sources::Source;

mod flow;
mod functions;
mod names;
#[cfg(test)]
mod tests;

const RULE: Ratchet = Ratchet {
    old: "crates/orewyn/src/bin/xtask/standards/waits/old",
    what: "fixed waits before an assertion",
    instead: "wait until it comes (`until`, `others_until`, `Player::until`), or name what \
              must not come (`nothing_for`, `stays`)",
    find: functions::fixed_waits,
};

/// Reports the fixed waits that are not in the lists.
pub(super) fn check(root: &Path, sources: &[Source], problems: &mut Vec<String>) -> Result<()> {
    let tests = |s: &&Source| s.path.starts_with("crates/") && s.path.contains("/tests/");
    RULE.check(root, sources.iter().filter(tests), problems)
}
