use serde_json::Value;

use crate::vanilla::progress::TriggerEvent;

/// The result of checking a condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The condition holds.
    True,
    /// The condition does not hold.
    False,
    /// orewyn cannot tell: a part is unsupported or a fact is not known.
    Unknown,
}

impl Verdict {
    /// Kleene's "and".
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::False, _) | (_, Self::False) => Self::False,
            (Self::True, Self::True) => Self::True,
            _ => Self::Unknown,
        }
    }

    /// Kleene's "or".
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        !(!self).and(!other)
    }
}

impl std::ops::Not for Verdict {
    type Output = Self;

    fn not(self) -> Self {
        match self {
            Self::True => Self::False,
            Self::False => Self::True,
            Self::Unknown => Self::Unknown,
        }
    }
}

impl From<bool> for Verdict {
    fn from(value: bool) -> Self {
        if value { Self::True } else { Self::False }
    }
}

/// The seam for conditions that another crate checks, such as loot conditions.
pub trait External {
    /// Checks the part named `part` with its JSON against an event.
    fn test(&self, part: &str, raw: &Value, event: &TriggerEvent) -> Verdict;
}

/// Checks nothing: every unsupported part stays undecided.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoExternal;

impl External for NoExternal {
    fn test(&self, _part: &str, _raw: &Value, _event: &TriggerEvent) -> Verdict {
        Verdict::Unknown
    }
}
