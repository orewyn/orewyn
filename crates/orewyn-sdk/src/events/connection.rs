//! What a player's connection did: `orewyn:player/connection`.

use super::{Event, Raised};
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// `orewyn:player/connection`: how healthy a player's connection was since the last tick
/// that had figures. It names no packet type. At most one a tick for each player, and none
/// in a tick in which the client sent nothing. React to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerConnection {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// Packets that say where the player is or looks.
    pub moves: u32,
    /// Packets that act in the world: swing, attack, use, dig and input.
    pub actions: u32,
    /// Packets about a screen: the inventory, containers, menus and dialogs.
    pub screens: u32,
    /// Chat messages, commands and requests for completions.
    pub chat: u32,
    /// Answers to what the instance asked, such as keep-alives and teleports.
    pub replies: u32,
    /// Every other packet.
    pub other: u32,
    /// The bytes of those packets, after decompression.
    pub bytes: u32,
    /// The most packets that were read together.
    pub burst: u32,
    /// Moves that were dropped: the client had not yet taken its new position.
    pub stale_moves: u32,
    /// Keep-alive answers that were dropped: nothing asked for them.
    pub unasked_replies: u32,
    /// Packets that were dropped: a value is not a finite number.
    pub invalid: u32,
    /// The share of the packet budget that is used up, 0 to 100.
    pub budget_used: u32,
    /// The round trip of the last answered keep-alive, in milliseconds.
    pub round_trip_ms: Option<u32>,
    /// How long the keep-alive that is not answered yet has waited, in milliseconds; 0
    /// when none waits.
    pub waiting_ms: u32,
}

impl Event for PlayerConnection {
    const NAME: &'static str = "orewyn:player/connection";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerConnection(e) => Some(e),
            _ => None,
        }
    }
}

/// The typed event of the figures.
pub(super) fn raised(player: PlayerHandle, seq: u64, c: &pe::ConnectionHealth) -> Raised {
    Raised::PlayerConnection(PlayerConnection {
        player,
        seq,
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
