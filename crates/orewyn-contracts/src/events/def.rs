//! The definition of an event: its fields, merge rules and timeout results.

use serde::Deserialize;

use crate::plugin::manifest::Role;

/// The Veto field that stops what an event is about, in each event that has one.
pub const CANCEL: &str = "cancel";

/// The kinds of decision. The precedence of the first five is fixed; the
/// last three are the operations of the other merge rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DecisionKind {
    /// Removes the Cancels of lower bands. Admin band only.
    Allow,
    /// Stops the event.
    Cancel,
    /// Sets the final value; modifiers do not apply.
    Override,
    /// Replaces the base value; modifiers still apply.
    Set,
    /// Add, multiply or clamp a number.
    Modify,
    /// Adds an element to a collection.
    Add,
    /// Removes an element from a collection.
    Remove,
    /// A step of a text pipeline.
    Transform,
}

impl DecisionKind {
    /// The name in manifests and sidecar files.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Cancel => "cancel",
            Self::Override => "override",
            Self::Set => "set",
            Self::Modify => "modify",
            Self::Add => "add",
            Self::Remove => "remove",
            Self::Transform => "transform",
        }
    }

    /// Whether two plugins of one band that use this kind on one field need a rank.
    #[must_use]
    pub const fn needs_rank(self) -> bool {
        matches!(self, Self::Override | Self::Set)
    }
}

/// How the decisions on one field combine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MergeRule {
    /// Allow, then cancel, by band.
    Veto,
    /// Override, then set, then modify.
    Value,
    /// Adds and removes; remove wins.
    SetOps,
    /// Transforms in turn, by band, rank and plugin ID.
    Pipeline,
}

impl MergeRule {
    /// The name in sidecar files.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Veto => "veto",
            Self::Value => "value",
            Self::SetOps => "set-ops",
            Self::Pipeline => "pipeline",
        }
    }

    /// The kinds that the rule accepts.
    #[must_use]
    pub const fn accepts(self) -> &'static [DecisionKind] {
        match self {
            Self::Veto => &[DecisionKind::Allow, DecisionKind::Cancel],
            Self::Value => &[
                DecisionKind::Override,
                DecisionKind::Set,
                DecisionKind::Modify,
            ],
            Self::SetOps => &[DecisionKind::Add, DecisionKind::Remove],
            Self::Pipeline => &[DecisionKind::Transform],
        }
    }
}

/// What a timeout or a trap counts as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Timeout {
    /// No decision.
    Open,
    /// A Cancel in the plugin's band.
    Closed,
}

/// The type of a field's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FieldType {
    /// Styled text.
    Text,
    /// A string.
    String,
    /// An integer in a range.
    Int,
    /// Bytes.
    Bytes,
    /// A list of server list sample entries.
    Entries,
    /// A player handle.
    Player,
    /// A yes or no with no value: the field of a Veto.
    Flag,
    /// A list of strings, decided as one value.
    Strings,
}

/// One field of an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDef {
    /// The field name.
    pub name: String,
    /// The type.
    pub ty: FieldType,
    /// For an integer field: the smallest value.
    pub min: i64,
    /// For an integer field: the largest value.
    pub max: i64,
    /// The merge rule.
    pub rule: MergeRule,
    /// The kinds that plugins may use on the field.
    pub kinds: Vec<DecisionKind>,
    /// The timeout result.
    pub timeout: Timeout,
    /// The apply check that the host runs against live state, if any.
    pub check: Option<String>,
}

/// An event that plugins can subscribe to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventDef {
    /// The event ID, `namespace:package/event`.
    pub id: String,
    /// The roles that handle it.
    pub roles: Vec<Role>,
    /// Whether the event names a world.
    pub world: bool,
    /// The fields, in the order of the sidecar file.
    pub fields: Vec<FieldDef>,
    /// A staged calculation: field names in order. Each stage's result is the next stage's default.
    pub stages: Vec<String>,
}

impl EventDef {
    /// The field with a name.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&FieldDef> {
        self.fields.iter().find(|f| f.name == name)
    }
}
