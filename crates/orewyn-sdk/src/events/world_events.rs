//! The world events: a player enters a world or leaves it, or a copy is reset.

use alloc::string::String;

use crate::handles::PlayerHandle;

/// Which world event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldEventKind {
    /// `orewyn:world/player-entered`.
    PlayerEntered,
    /// `orewyn:world/player-left`.
    PlayerLeft,
    /// `orewyn:world/reset`: a copy went back to its template. There is no player.
    Reset,
}

impl WorldEventKind {
    /// The event ID: `orewyn:world/player-entered`, `orewyn:world/player-left` or `orewyn:world/reset`.
    #[must_use]
    pub const fn event_name(self) -> &'static str {
        match self {
            Self::PlayerEntered => "orewyn:world/player-entered",
            Self::PlayerLeft => "orewyn:world/player-left",
            Self::Reset => "orewyn:world/reset",
        }
    }
}

/// A player entered a world or left it. The host raises these for the
/// worlds that the plugin copy sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldEvent {
    /// Entered or left.
    pub kind: WorldEventKind,
    /// The player. After a disconnect the handle is stale.
    pub player: PlayerHandle,
    /// The world that the player entered or left.
    pub world: String,
    /// The world the player came from (entered) or goes to (left); empty at
    /// join and at disconnect.
    pub other_world: String,
}

/// The SDK's world event, or `None` for one that it does not know.
pub(crate) fn world_event(
    e: crate::world::orewyn::plugin::types::WorldEvent,
) -> Option<WorldEvent> {
    let kind = match e.event.as_str() {
        "orewyn:world/player-entered" => WorldEventKind::PlayerEntered,
        "orewyn:world/player-left" => WorldEventKind::PlayerLeft,
        "orewyn:world/reset" => WorldEventKind::Reset,
        _ => return None,
    };
    Some(WorldEvent {
        kind,
        player: PlayerHandle::from_wit(e.player),
        world: e.world_name,
        other_world: e.other_world,
    })
}
