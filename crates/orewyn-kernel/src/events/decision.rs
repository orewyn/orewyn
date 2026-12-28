//! Decisions, their sort key and the outcome that the inspector shows.

use orewyn_contracts::{Band, PluginId};

/// Who made a decision: the plugin, its band after the config moved it, and
/// its place in `events.rank`. Derived order: band, rank, plugin ID.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Origin {
    /// The band.
    pub band: Band,
    /// The index in `events.rank`; plugins that are not ranked come after all that are.
    pub rank: u32,
    /// The plugin.
    pub plugin: PluginId,
}

/// A decision and who made it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry<Op> {
    /// Who.
    pub origin: Origin,
    /// What.
    pub op: Op,
}

/// An operation that has a place in the order of kinds.
pub trait Precedence {
    /// 1 Allow, 2 Cancel, 3 Override, 4 Set, 5 Modify. A lower number wins.
    fn precedence(&self) -> u8;
}

/// Why a decision did not win.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Why {
    /// A decision of a higher kind decided the field.
    LowerKind,
    /// A decision of a higher band decided the field.
    LowerBand,
    /// A decision of the same band with a better rank decided the field.
    LowerRank,
    /// A Remove took the element out.
    Removed,
    /// An Allow of a higher band took the Cancel away.
    Allowed,
    /// An Allow outside the admin band does nothing.
    NotAdmin,
    /// The clamps had no common range; the first clamp in order was used.
    EmptyClamp,
    /// The field is not a number, so a modifier has nothing to change.
    NotNumeric,
}

impl Why {
    /// The word of the inspector file.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LowerKind => "lower-kind",
            Self::LowerBand => "lower-band",
            Self::LowerRank => "lower-rank",
            Self::Removed => "removed",
            Self::Allowed => "allowed",
            Self::NotAdmin => "not-admin",
            Self::EmptyClamp => "empty-clamp",
            Self::NotNumeric => "not-numeric",
        }
    }
}

/// What became of one decision.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Outcome {
    /// It decided the field.
    Won,
    /// It has the value of the winner, so it is not a conflict.
    Agreed,
    /// It is one of many that combine: a modifier, an add, a transform.
    Combined,
    /// It lost.
    Lost(Why),
    /// It won, but its check failed against live state; the check is named.
    Dropped(String),
    /// The plugin timed out or trapped.
    TimedOut,
    /// The plugin passed the soft deadline.
    Overran,
}

/// A decision with its outcome, in sort order.
#[derive(Debug, Clone, PartialEq)]
pub struct Ranked<Op> {
    /// Who.
    pub origin: Origin,
    /// What.
    pub op: Op,
    /// What became of it.
    pub outcome: Outcome,
}

/// Sorts decisions by (kind precedence, band, rank, plugin ID). The sort is
/// stable, so decisions of one plugin keep their order. Thus the result of a
/// merge does not depend on the order in which plugins were called.
pub(crate) fn sorted<Op: Precedence>(mut entries: Vec<Entry<Op>>) -> Vec<Entry<Op>> {
    entries.sort_by(|a, b| {
        a.op.precedence()
            .cmp(&b.op.precedence())
            .then_with(|| a.origin.cmp(&b.origin))
    });
    entries
}

/// Why `loser` lost to `winner` when both have the same kind.
pub(crate) fn why_lower(winner: &Origin, loser: &Origin) -> Why {
    if winner.band == loser.band {
        Why::LowerRank
    } else {
        Why::LowerBand
    }
}
