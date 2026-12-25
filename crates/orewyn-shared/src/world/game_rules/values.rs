//! The values of every rule of one world.

use alloc::format;
use alloc::string::String;

use super::{BoolRule, GameRule, IntRule, RuleKind, RuleValue};

impl RuleValue {
    /// The value that a word names for a rule, as `/gamerule` reads it. The bounds of a
    /// number are checked by [`GameRules::set`].
    ///
    /// # Errors
    ///
    /// The word is not of the rule's type, with vanilla's message.
    pub fn parse(rule: GameRule, word: &str) -> Result<Self, String> {
        match rule.kind() {
            RuleKind::Bool { .. } => word.parse().map(Self::Bool).map_err(|_| {
                format!("Invalid boolean, expected 'true' or 'false' but found '{word}'")
            }),
            RuleKind::Int { .. } => word
                .parse()
                .map(Self::Int)
                .map_err(|_| format!("Invalid integer '{word}'")),
        }
    }
}

/// A rule that changed: the event that the change causes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "hand the change on, or the behaviour that depends on the rule misses it"]
pub struct RuleChange {
    /// The rule.
    pub rule: GameRule,
    /// The value before.
    pub old: RuleValue,
    /// The value now.
    pub new: RuleValue,
}

/// Why a value was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RuleError {
    /// A number for a boolean rule, or the other way round.
    WrongType(GameRule),
    /// A number outside the rule's bounds.
    OutOfRange(GameRule, i32),
}

impl core::fmt::Display for RuleError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::WrongType(rule) => write!(f, "{}: wrong type of value", rule.id()),
            Self::OutOfRange(rule, v) => write!(f, "{}: {v} is out of range", rule.id()),
        }
    }
}

impl core::error::Error for RuleError {}

/// The game rules of one world. A new one holds vanilla's defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameRules {
    /// By the rule's position in the registry; a boolean is 0 or 1.
    values: [i32; GameRule::ALL.len()],
}

impl Default for GameRules {
    fn default() -> Self {
        Self {
            values: GameRule::ALL.map(|r| raw(r.default_value())),
        }
    }
}

fn raw(value: RuleValue) -> i32 {
    match value {
        RuleValue::Bool(b) => i32::from(b),
        RuleValue::Int(i) => i,
    }
}

impl GameRules {
    /// The value of a rule.
    #[must_use]
    pub fn value(&self, rule: GameRule) -> RuleValue {
        // The array has a slot for every variant, so the default is never used.
        let v = self.values.get(rule as usize).copied().unwrap_or_default();
        match rule.kind() {
            RuleKind::Bool { .. } => RuleValue::Bool(v != 0),
            RuleKind::Int { .. } => RuleValue::Int(v),
        }
    }

    /// The value of a boolean rule.
    #[must_use]
    pub fn bool(&self, key: BoolRule) -> bool {
        self.value(key.rule()) == RuleValue::Bool(true)
    }

    /// The value of a whole-number rule.
    #[must_use]
    pub fn int(&self, key: IntRule) -> i32 {
        raw(self.value(key.rule()))
    }

    /// Sets a rule. Returns the change, or `None` if the rule had the value already.
    ///
    /// # Errors
    ///
    /// Fails if the value has the wrong type or is out of the rule's bounds.
    pub fn set(
        &mut self,
        rule: GameRule,
        value: RuleValue,
    ) -> Result<Option<RuleChange>, RuleError> {
        match (rule.kind(), value) {
            (RuleKind::Bool { .. }, RuleValue::Bool(_)) => {}
            (RuleKind::Int { min, max, .. }, RuleValue::Int(v)) => {
                if !(min..=max).contains(&v) {
                    return Err(RuleError::OutOfRange(rule, v));
                }
            }
            _ => return Err(RuleError::WrongType(rule)),
        }
        let old = self.value(rule);
        if let Some(slot) = self.values.get_mut(rule as usize) {
            *slot = raw(value);
        }
        Ok((old != value).then_some(RuleChange {
            rule,
            old,
            new: value,
        }))
    }
}

#[cfg(test)]
mod tests;
