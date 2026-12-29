//! What objectives and scores look like.

use alloc::string::String;

use crate::text::Text;

/// What players see in place of a score's number.
// closed: the client knows these three
#[derive(Debug, Clone, PartialEq, Eq)]
// twin type: the SDK's `Text` and the instance's are different types
pub enum NumberFormat {
    /// Nothing.
    Blank,
    /// The number, in the colour and styles of the first part of the text. Its words are
    /// not shown.
    Styled(Text),
    /// This text.
    Fixed(Text),
}

/// An objective as [`Ctx::objective`](crate::ctx::Ctx::objective) reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectiveDetails {
    /// The line that a player sees above the scores.
    pub title: Text,
    /// What it counts, as vanilla names it: `dummy`, `trigger`, `playerKillCount`.
    pub criterion: String,
    /// Whether the tab list draws the numbers as hearts.
    pub hearts: bool,
    /// What players see in place of the numbers, `None` for the numbers.
    pub number_format: Option<NumberFormat>,
    /// Whether the display name of a score follows the name of its holder. Whoever changes
    /// a score sets the name.
    pub auto_update: bool,
}

/// What one score looks like, as [`Ctx::score_looks`](crate::ctx::Ctx::score_looks) reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
// twin type: the SDK's `Text` and the instance's are different types
pub struct ScoreLooks {
    /// The name shown in place of the holder's.
    pub name: Option<Text>,
    /// What is shown in place of the number, over the objective's format.
    pub number_format: Option<NumberFormat>,
}
