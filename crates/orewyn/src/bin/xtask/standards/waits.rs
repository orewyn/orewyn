//! A test waits for what must happen, never for a fixed time, because a busy machine answers
//! later than any window
//! ([ADR-3032](../../../../../../docs/adr/ADR-3032-the-check-refuses-fixed-waits-in-tests.md)).
//!
//! [`functions`] finds the fixed waits that an assertion relies on, and there may be none.

use anyhow::Result;

use super::sources::{self, Source};

mod flow;
mod functions;
mod names;
#[cfg(test)]
mod tests;

/// Reports the fixed waits in tests.
pub(super) fn check(sources: &[Source], problems: &mut Vec<String>) -> Result<()> {
    let tests = |s: &&Source| s.path.starts_with("crates/") && s.path.contains("/tests/");
    sources::refuse(
        sources.iter().filter(tests),
        |source| functions::fixed_waits(&source.path, &source.text),
        "fixed waits before an assertion",
        "wait until it comes (`until`, `others_until`, `Player::until`), or name what must not \
         come (`nothing_for`, `stays`)",
        problems,
    )
}
