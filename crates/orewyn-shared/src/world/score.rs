//! One score of the scoreboard.

/// One score.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Score {
    /// The number.
    pub value: i32,
    /// Whether the holder can use the trigger.
    pub enabled: bool,
}
