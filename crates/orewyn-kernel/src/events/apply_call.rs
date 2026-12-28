//! The apply hook of an event that a plugin defines, as it crosses to the plugin.

use super::wire::FieldResult;

/// The call of an apply hook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyRequest {
    /// The event type.
    pub event: String,
    /// The event ID.
    pub id: u64,
    /// The world, or empty.
    pub world: String,
    /// The payload of the event.
    pub payload: Vec<u8>,
    /// The resolved fields.
    pub fields: Vec<FieldResult>,
}

/// The answer of an apply hook.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Verdict {
    /// The check that failed, by name; `None` if the result stands.
    pub failed_check: Option<String>,
}
