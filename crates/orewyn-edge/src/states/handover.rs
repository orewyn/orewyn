//! What a player who stays in play takes from one instance to the next
//! ([ADR-3215](../../../../docs/adr/ADR-3215-seamless-switches.md)).

use std::time::Instant;

use crate::protocol::generated::types::ChatSessionData;

use super::control::Control;

/// The state of the client that the next instance starts from.
pub(crate) struct Handover {
    /// What the client holds.
    pub(crate) control: Control,
    /// The keep-alive that the client still has to answer.
    pub(crate) pending: Option<(i64, Instant)>,
    /// The chat session that the client signs with; it sends it only once.
    pub(crate) chat_session: Option<ChatSessionData>,
}

impl Handover {
    /// The entity ID that the client has.
    pub(crate) const fn entity_id(&self) -> i32 {
        self.control.entity_id
    }
}
