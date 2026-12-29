//! What a client is shown of the scoreboard of the instance.

/// A change of the scoreboard that a client is told of.
#[derive(Debug, Clone, PartialEq)]
pub enum SeenScoreboard {
    /// An objective, with its title.
    Objective(String, String),
    /// An objective is gone.
    ObjectiveRemoved(String),
    /// The objective that a slot shows, empty for none.
    Display(i32, String),
    /// A score: objective, holder and number.
    Score(String, String, i32),
    /// An objective with a number format: name, title and format.
    FormattedObjective(String, String, String),
    /// A score with a display name or a number format: objective, holder, number, name
    /// and format, each empty where the score has none.
    LookedScore(String, String, i32, String, String),
    /// A score is gone: objective and holder.
    ScoreRemoved(String, String),
}
