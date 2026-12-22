//! The world events: a player enters a world or leaves it, or a copy is reset.

use alloc::string::String;

use crate::handles::PlayerHandle;

/// Which world event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldEventKind {
    /// `loam:world/player-entered`.
    PlayerEntered,
    /// `loam:world/player-left`.
    PlayerLeft,
    /// `loam:world/reset`: a copy went back to its template. There is no player.
    Reset,
}

impl WorldEventKind {
    /// The event ID: `loam:world/player-entered`, `loam:world/player-left` or `loam:world/reset`.
    #[must_use]
    pub const fn event_name(self) -> &'static str {
        match self {
            Self::PlayerEntered => "loam:world/player-entered",
            Self::PlayerLeft => "loam:world/player-left",
            Self::Reset => "loam:world/reset",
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
pub(crate) fn world_event(e: crate::world::loam::plugin::types::WorldEvent) -> Option<WorldEvent> {
    let kind = match e.event.as_str() {
        "loam:world/player-entered" => WorldEventKind::PlayerEntered,
        "loam:world/player-left" => WorldEventKind::PlayerLeft,
        "loam:world/reset" => WorldEventKind::Reset,
        _ => return None,
    };
    Some(WorldEvent {
        kind,
        player: PlayerHandle::from_wit(e.player),
        world: e.world_name,
        other_world: e.other_world,
    })
}
