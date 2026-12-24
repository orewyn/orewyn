//! Game rules as the management protocol names them.

use orewyn_shared::world::game_rules::{GameRule, RuleKind, RuleValue};
use serde::{Deserialize, Serialize};

/// The value of a rule, as it is recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RuleData {
    /// A `true` or `false` rule.
    Bool(bool),
    /// A whole-number rule.
    Int(i32),
}

impl From<RuleValue> for RuleData {
    fn from(value: RuleValue) -> Self {
        match value {
            RuleValue::Bool(b) => Self::Bool(b),
            RuleValue::Int(i) => Self::Int(i),
        }
    }
}

impl From<RuleData> for RuleValue {
    fn from(value: RuleData) -> Self {
        match value {
            RuleData::Bool(b) => Self::Bool(b),
            RuleData::Int(i) => Self::Int(i),
        }
    }
}

/// One rule with its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleState {
    /// The ID, such as `minecraft:keep_inventory`.
    pub key: String,
    /// The value.
    pub value: RuleData,
}

impl RuleState {
    /// The state of `rule` at `value`.
    #[must_use]
    pub fn new(rule: GameRule, value: RuleValue) -> Self {
        Self {
            key: rule.id().to_owned(),
            value: value.into(),
        }
    }

    /// The rule of the key, unless this build does not list it: vanilla has an
    /// experimental rule only with its experiment turned on.
    #[must_use]
    pub fn rule_of(key: &str) -> Option<GameRule> {
        GameRule::from_id(key).filter(|r| !r.is_experimental())
    }

    /// The type as the protocol names it.
    #[must_use]
    pub const fn kind_name(rule: GameRule) -> &'static str {
        match rule.kind() {
            RuleKind::Bool { .. } => "boolean",
            RuleKind::Int { .. } => "integer",
        }
    }
}
