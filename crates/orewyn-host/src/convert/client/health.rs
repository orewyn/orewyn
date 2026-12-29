//! How well a player's connection is doing, to the event's type.

use crate::model::health::ConnectionHealth;
use crate::plugin::host::bindings::orewyn::player::events as pe;

pub(super) fn connection(c: &ConnectionHealth) -> pe::ClientAction {
    pe::ClientAction::Connection(pe::ConnectionHealth {
        moves: c.moves,
        actions: c.actions,
        screens: c.screens,
        chat: c.chat,
        replies: c.replies,
        other: c.other,
        bytes: c.bytes,
        burst: c.burst,
        stale_moves: c.stale_moves,
        unasked_replies: c.unasked_replies,
        invalid: c.invalid,
        budget_used: c.budget_used,
        round_trip_ms: c.round_trip_ms,
        waiting_ms: c.waiting_ms,
    })
}
