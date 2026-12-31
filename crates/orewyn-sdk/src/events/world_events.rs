//! The world events: players, resets and settings, entities, and worlds and chunks.

use alloc::string::String;

use crate::Uuid;
use crate::handles::PlayerHandle;
use crate::{ChunkPos, Vec3};

/// Which world event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WorldEventKind {
    /// `orewyn:world/player-entered`.
    PlayerEntered,
    /// `orewyn:world/player-left`.
    PlayerLeft,
    /// `orewyn:world/permissions-wanted`: a plugin with `host:permissions/write` sets the
    /// permissions of the player, also when it has none to set. The player runs no command
    /// until then.
    PermissionsWanted,
    /// `orewyn:world/reset`: a copy went back to its template. There is no player.
    Reset,
    /// `orewyn:world/settings-changed`: a setting of a world was set, which
    /// [`WorldEvent::setting`] names. There is no player.
    SettingsChanged,
    /// `orewyn:world/entity-spawned`: an entity appeared. There is no player.
    EntitySpawned,
    /// `orewyn:world/entity-removed`: an entity is gone. There is no player.
    EntityRemoved,
    /// `orewyn:world/loaded`: a world loaded. There is no player.
    Loaded,
    /// `orewyn:world/unloaded`: a temporary world unloads. There is no player.
    Unloaded,
    /// `orewyn:world/chunk-loaded`: a chunk is ready. There is no player.
    ChunkLoaded,
    /// `orewyn:world/chunk-unloaded`: a ready chunk left memory. There is no player.
    ChunkUnloaded,
    /// `orewyn:world/chunk-generated`: the generator finished a chunk. There is no player.
    ChunkGenerated,
}

impl WorldEventKind {
    /// The event ID, such as `orewyn:world/player-entered`.
    #[must_use]
    pub const fn event_name(self) -> &'static str {
        match self {
            Self::PlayerEntered => "orewyn:world/player-entered",
            Self::PlayerLeft => "orewyn:world/player-left",
            Self::PermissionsWanted => "orewyn:world/permissions-wanted",
            Self::Reset => "orewyn:world/reset",
            Self::SettingsChanged => "orewyn:world/settings-changed",
            Self::EntitySpawned => "orewyn:world/entity-spawned",
            Self::EntityRemoved => "orewyn:world/entity-removed",
            Self::Loaded => "orewyn:world/loaded",
            Self::Unloaded => "orewyn:world/unloaded",
            Self::ChunkLoaded => "orewyn:world/chunk-loaded",
            Self::ChunkUnloaded => "orewyn:world/chunk-unloaded",
            Self::ChunkGenerated => "orewyn:world/chunk-generated",
        }
    }
}

/// What of a world was set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WorldSetting {
    /// The time of day, or how its clock runs.
    Time,
    /// The weather.
    Weather,
    /// The difficulty.
    Difficulty,
    /// A game rule.
    Rule,
    /// The world border.
    Border,
    /// The spawn point.
    Spawn,
}

/// The entity of an entity event, such as a dropped item or an entity that a plugin spawned. It is
/// never a player, an NPC or a falling block.
#[derive(Debug, Clone, PartialEq)]
pub struct EventEntity {
    /// Its type, without `minecraft:`.
    pub kind: String,
    /// The ID of the plugin that spawned it. Empty for an entity of the host.
    pub plugin: String,
    /// That plugin's number for it.
    pub number: u32,
    /// Its UUID, which names it for [`Ctx::entity_data`](crate::Ctx::entity_data).
    pub uuid: Uuid,
    /// Where it was.
    pub position: Vec3,
}

/// Something happened in a world. A player entered or left, a copy was reset, or an entity appeared
/// or went. The world or a chunk of it loaded or went. The host raises these events for every
/// world.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldEvent {
    /// Entered or left.
    pub kind: WorldEventKind,
    /// The player. After a disconnect the handle is stale.
    pub player: PlayerHandle,
    /// The world that the player entered or left.
    pub world: String,
    /// The world that the player came from (entered) or goes to (left). Empty at join and at
    /// disconnect.
    pub other_world: String,
    /// The entity of an entity event, such as a dropped item or an entity that a plugin spawned. It
    /// is never a player, an NPC or a falling block.
    pub entity: Option<EventEntity>,
    /// The chunk of a chunk event.
    pub chunk: Option<ChunkPos>,
}

impl WorldEvent {
    /// What was set, for [`WorldEventKind::SettingsChanged`].
    #[must_use]
    pub fn setting(&self) -> Option<WorldSetting> {
        if self.kind != WorldEventKind::SettingsChanged {
            return None;
        }
        Some(match self.other_world.as_str() {
            "time" => WorldSetting::Time,
            "weather" => WorldSetting::Weather,
            "difficulty" => WorldSetting::Difficulty,
            "rule" => WorldSetting::Rule,
            "border" => WorldSetting::Border,
            "spawn" => WorldSetting::Spawn,
            _ => return None,
        })
    }
}

/// The SDK's world event, or `None` for one that it does not know.
pub(crate) fn world_event(
    e: crate::world::orewyn::plugin::types::WorldEvent,
) -> Option<WorldEvent> {
    let kind = match e.event.as_str() {
        "orewyn:world/player-entered" => WorldEventKind::PlayerEntered,
        "orewyn:world/player-left" => WorldEventKind::PlayerLeft,
        "orewyn:world/permissions-wanted" => WorldEventKind::PermissionsWanted,
        "orewyn:world/reset" => WorldEventKind::Reset,
        "orewyn:world/settings-changed" => WorldEventKind::SettingsChanged,
        "orewyn:world/entity-spawned" => WorldEventKind::EntitySpawned,
        "orewyn:world/entity-removed" => WorldEventKind::EntityRemoved,
        "orewyn:world/loaded" => WorldEventKind::Loaded,
        "orewyn:world/unloaded" => WorldEventKind::Unloaded,
        "orewyn:world/chunk-loaded" => WorldEventKind::ChunkLoaded,
        "orewyn:world/chunk-unloaded" => WorldEventKind::ChunkUnloaded,
        "orewyn:world/chunk-generated" => WorldEventKind::ChunkGenerated,
        _ => return None,
    };
    Some(WorldEvent {
        kind,
        player: PlayerHandle::from_wit(e.player),
        world: e.world_name,
        other_world: e.other_world,
        entity: e.entity.map(event_entity),
        chunk: e.chunk.map(|c| [c.x, c.z]).map(Into::into),
    })
}

/// The SDK's entity of an event.
pub(super) fn event_entity(i: crate::world::orewyn::plugin::types::EntityInfo) -> EventEntity {
    EventEntity {
        kind: i.kind,
        plugin: i.plugin,
        number: i.number,
        uuid: Uuid::halves(i.uuid_high, i.uuid_low),
        position: [i.x, i.y, i.z].into(),
    }
}
