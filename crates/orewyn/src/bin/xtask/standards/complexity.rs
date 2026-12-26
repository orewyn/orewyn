//! A function stays easy to follow, however short it is
//! ([ADR-0538](../../../../../../docs/adr/ADR-0538-limit-the-complexity-of-a-function.md)).
//!
//! The score is the cognitive complexity: one for each branch, loop, labelled
//! jump and run of `&&` or `||`, and one more for each level that a branch or a
//! loop is nested in. A flat `match` costs one, however many arms it has, and
//! the inside of a macro costs nothing.

use super::sources::Source;
use anyhow::{Context, Result};
use score::{Scored, scores};

mod score;
#[cfg(test)]
mod tests;

/// The highest score of a function without a mark.
const MAX_SCORE: usize = 20;

/// Starts the mark on the line above a function that may score more:
/// `// complexity: 24, why it is not split`.
const MARK: &str = "// complexity: ";

/// Reports each function above [`MAX_SCORE`], or above the score of its mark,
/// and each mark that is too high.
pub(super) fn check(sources: &[Source], problems: &mut Vec<String>) -> Result<()> {
    for Source { path, text } in sources.iter().filter(|s| s.is_hand_written()) {
        let lines: Vec<&str> = text.lines().collect();
        for f in scores(text).with_context(|| format!("parsing {path}"))? {
            let above = f.line.checked_sub(2).and_then(|i| lines.get(i));
            let mark = above.and_then(|line| line.trim_start().strip_prefix(MARK));
            if let Some(wrong) = f.problem(mark) {
                problems.push(format!("{path}:{}: {wrong}", f.line));
            }
        }
    }
    Ok(())
}

impl Scored {
    /// What is wrong with the function, given the text of its mark.
    fn problem(&self, mark: Option<&str>) -> Option<String> {
        let Self { name, score, .. } = self;
        let Some(mark) = mark else {
            return (*score > MAX_SCORE).then(|| {
                format!(
                    "`{name}` has a complexity of {score}, more than {MAX_SCORE}: return early, \
                     or move a nested part into a function of its own"
                )
            });
        };
        let (allowed, reason) = mark.split_once(',').unwrap_or((mark, ""));
        if *score <= MAX_SCORE {
            Some(format!("`{name}` is simple enough: remove its mark"))
        } else if reason.trim().is_empty() {
            Some(format!("the mark of `{name}` gives no reason"))
        } else if allowed.parse() != Ok(*score) {
            Some(format!(
                "`{name}` has a complexity of {score}, and its mark says {allowed}: make it \
                 simpler, or lower the mark"
            ))
        } else {
            None
        }
    }
}
