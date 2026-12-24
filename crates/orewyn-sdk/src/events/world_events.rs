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
    /// `orewyn:world/entity-spawned`: an entity appeared. There is no player.
    EntitySpawned,
    /// `orewyn:world/entity-removed`: an entity is gone. There is no player.
    EntityRemoved,
}

impl WorldEventKind {
    /// The event ID, such as `orewyn:world/player-entered`.
    #[must_use]
    pub const fn event_name(self) -> &'static str {
        match self {
            Self::PlayerEntered => "orewyn:world/player-entered",
            Self::PlayerLeft => "orewyn:world/player-left",
            Self::Reset => "orewyn:world/reset",
            Self::EntitySpawned => "orewyn:world/entity-spawned",
            Self::EntityRemoved => "orewyn:world/entity-removed",
        }
    }
}

/// The entity of an entity event: any that is no player, NPC or falling block,
/// such as a dropped item or one that a plugin spawned.
#[derive(Debug, Clone, PartialEq)]
pub struct EventEntity {
    /// Its type, without `minecraft:`.
    pub kind: String,
    /// The ID of the plugin that spawned it; empty for one of the host.
    pub plugin: String,
    /// That plugin's number for it.
    pub number: u32,
    /// Where it was.
    pub position: [f64; 3],
}

/// Something happened in a world: a player entered or left, a copy was reset
/// or an entity appeared or went. The host raises these for the worlds that the
/// plugin copy sees.
#[derive(Debug, Clone, PartialEq)]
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
    /// The entity of an entity event.
    pub entity: Option<EventEntity>,
}

/// The SDK's world event, or `None` for one that it does not know.
pub(crate) fn world_event(
    e: crate::world::orewyn::plugin::types::WorldEvent,
) -> Option<WorldEvent> {
    let kind = match e.event.as_str() {
        "orewyn:world/player-entered" => WorldEventKind::PlayerEntered,
        "orewyn:world/player-left" => WorldEventKind::PlayerLeft,
        "orewyn:world/reset" => WorldEventKind::Reset,
        "orewyn:world/entity-spawned" => WorldEventKind::EntitySpawned,
        "orewyn:world/entity-removed" => WorldEventKind::EntityRemoved,
        _ => return None,
    };
    Some(WorldEvent {
        kind,
        player: PlayerHandle::from_wit(e.player),
        world: e.world_name,
        other_world: e.other_world,
        entity: e.entity.map(|i| EventEntity {
            kind: i.kind,
            plugin: i.plugin,
            number: i.number,
            position: [i.x, i.y, i.z],
        }),
    })
}
