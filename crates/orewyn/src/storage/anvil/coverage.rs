//! Coverage tables: every entry of a registry is assigned to exactly one milestone.
//!
//! A table is text with one `<name> <milestone>` pair on each line; `#` starts a
//! comment. [`check`] compares it with a registry, so a test fails when the game
//! adds an entry that no milestone owns. Entity types use it first
//! (`coverage/entity-types.txt`); blocks can use it the same way.

use std::collections::{BTreeMap, BTreeSet};

/// Why a table does not cover a registry.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Problem {
    /// A line is not a name and a milestone.
    #[error("line {0} is not `<name> <milestone>`")]
    BadLine(usize),
    /// The milestone is not one of the allowed ones.
    #[error("{name}: {milestone} is not an allowed milestone")]
    BadMilestone {
        /// The entry.
        name: String,
        /// Its milestone.
        milestone: String,
    },
    /// An entry is listed twice.
    #[error("{0} is listed twice")]
    Duplicate(String),
    /// The registry has an entry that the table does not.
    #[error("{0} has no milestone")]
    Missing(String),
    /// The table has an entry that the registry does not.
    #[error("{0} is not in the registry")]
    Unknown(String),
}

/// The table as entry to milestone, with the problems of its own lines.
#[must_use]
pub fn parse<'a>(
    table: &'a str,
    allowed: &dyn Fn(&str) -> bool,
) -> (BTreeMap<&'a str, &'a str>, Vec<Problem>) {
    let mut entries = BTreeMap::new();
    let mut problems = Vec::new();
    for (index, line) in table.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default();
        let mut words = line.split_whitespace();
        match (words.next(), words.next(), words.next()) {
            (None, ..) => {}
            (Some(name), Some(milestone), None) => {
                if !allowed(milestone) {
                    problems.push(Problem::BadMilestone {
                        name: name.into(),
                        milestone: milestone.into(),
                    });
                }
                if entries.insert(name, milestone).is_some() {
                    problems.push(Problem::Duplicate(name.into()));
                }
            }
            _ => problems.push(Problem::BadLine(index + 1)),
        }
    }
    (entries, problems)
}

/// Every way `table` fails to give each name of `registry` exactly one allowed
/// milestone. Empty means it covers the registry.
#[must_use]
pub fn check<'a>(
    table: &str,
    registry: impl IntoIterator<Item = &'a str>,
    allowed: &dyn Fn(&str) -> bool,
) -> Vec<Problem> {
    let (entries, mut problems) = parse(table, allowed);
    let registry: BTreeSet<&str> = registry.into_iter().collect();
    let missing = registry.iter().filter(|n| !entries.contains_key(*n));
    problems.extend(missing.map(|n| Problem::Missing((*n).to_owned())));
    let unknown = entries.keys().filter(|n| !registry.contains(*n));
    problems.extend(unknown.map(|n| Problem::Unknown((*n).to_owned())));
    problems
}
