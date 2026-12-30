//! What a player who stays in play takes from one instance to the next
//! ([ADR-3215](../../../../docs/adr/ADR-3215-seamless-switches.md)).

use std::time::Instant;

use crate::model::Transition;
use crate::protocol::Uuid;
use crate::protocol::generated::types::ChatSessionData;

use super::control::Control;
use super::switch::Next;
use crate::edge::context::EdgeContext;

/// The state of the client that the next instance starts from.
pub(crate) struct Handover {
    /// What the client holds.
    pub(crate) control: Control,
    /// The keep-alive that the client still has to answer.
    pub(crate) pending: Option<(i64, Instant)>,
    /// The chat session that the client signs with; it sends it only once.
    pub(crate) chat_session: Option<ChatSessionData>,
    /// The plugin wants the client kept in play whatever differs.
    pub(crate) unchecked: bool,
}

impl Handover {
    /// What goes with the player to `next`, if the client stays in play.
    pub(crate) fn of(
        next: &Next,
        ctx: &EdgeContext,
        player: Uuid,
        (control, pending): (&mut Control, Option<(i64, Instant)>),
    ) -> Option<Box<Self>> {
        next.seamless().then(|| {
            Box::new(Self {
                control: std::mem::take(control),
                pending,
                chat_session: ctx.roster.chat_session(player),
                unchecked: next.transition() == Transition::Unchecked,
            })
        })
    }

    /// The entity ID that the client has.
    pub(crate) const fn entity_id(&self) -> i32 {
        self.control.entity_id
    }
}
