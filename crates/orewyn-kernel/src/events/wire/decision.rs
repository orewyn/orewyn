//! A decision of a plugin and the values that it carries.

use crate::model::{SampleEntry, Text};
use orewyn_contracts::DecisionKind;
use orewyn_contracts::contracts::Handle;

/// The value of a field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Datum {
    /// Styled text.
    Text(Text),
    /// A string.
    Str(String),
    /// An integer.
    Int(i64),
    /// Bytes.
    Bytes(Vec<u8>),
    /// A server list sample line.
    Entry(SampleEntry),
    /// A player. The host checks it again when it applies a decision.
    Player(Handle),
    /// A yes with no value.
    Flag,
    /// Lines of text, such as the pages of a book.
    Strings(Vec<String>),
}

/// One step of a text pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Text before the input.
    Prefix(Text),
    /// Text after the input.
    Suffix(Text),
    /// Colours every span of the input.
    Color(String),
    /// Throws the input away.
    Replace(Text),
}

/// A change of a number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Modifier {
    /// Add.
    Plus(f64),
    /// Multiply.
    Times(f64),
    /// Limit to a range.
    Clamp(f64, f64),
}

/// A decision with its payload.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// Removes the Cancels of lower bands.
    Allow,
    /// Stops the event.
    Cancel,
    /// The final value.
    Override(Datum),
    /// The base value.
    Set(Datum),
    /// A change of a number.
    Modify(Modifier),
    /// An element for a collection.
    Add(Datum),
    /// Takes an element out of a collection.
    Remove(Datum),
    /// A step of a pipeline.
    Transform(Step),
}

impl Op {
    /// The kind that a manifest declares for this decision.
    #[must_use]
    pub const fn kind(&self) -> DecisionKind {
        match self {
            Self::Allow => DecisionKind::Allow,
            Self::Cancel => DecisionKind::Cancel,
            Self::Override(_) => DecisionKind::Override,
            Self::Set(_) => DecisionKind::Set,
            Self::Modify(_) => DecisionKind::Modify,
            Self::Add(_) => DecisionKind::Add,
            Self::Remove(_) => DecisionKind::Remove,
            Self::Transform(_) => DecisionKind::Transform,
        }
    }
}

/// A decision for one field.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    /// The field.
    pub field: String,
    /// What the plugin decided.
    pub op: Op,
}
