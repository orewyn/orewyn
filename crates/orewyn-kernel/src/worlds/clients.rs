//! What plugins read and change about a player's client: its mode, abilities, kicks, teleports
//! ([ADR-0089](../../../../docs/adr/ADR-0089-host-clients-and-the-setback-rule.md)).
//!
//! Reads answer from the directory as of the last applied change. Changes are queued like
//! every other request and applied after the plugin calls of a tick.

mod shared;
mod sound;
pub use shared::Shared;
pub use sound::SoundSource;

use crate::model::{
    Abilities, BodyChange, ClientInfo, DeedItem, GameMode, NamedSound, PlayerAdvancements,
    PlayerCommand, Stance, Station, Text, Vitals, statistics::StatType, statistics::Statistics,
};
use orewyn_contracts::contracts::Handle;
use uuid::Uuid;

use super::{Op, Sender, Worlds, lock_err};
use crate::kernel::store::EntityId;

/// What the kernel knows about a player's client.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClientRow {
    /// Nil before the player's first tick.
    pub uuid: Uuid,
    /// The name the player joined with.
    pub name: String,
    /// The game mode.
    pub mode: GameMode,
    /// The abilities.
    pub abilities: Abilities,
    /// What the client said about itself.
    pub info: ClientInfo,
    /// The round trip of the last keep-alive in milliseconds; `None` before the first.
    pub latency: Option<u32>,
    /// The operator level, 0 for none.
    pub operator: u8,
    /// What the body does, as of the start of this tick.
    pub stance: Stance,
    /// `[yaw, pitch]` of where the player looks, as of the start of this tick.
    pub rotation: [f32; 2],
    /// What the player sits on, as of the start of this tick.
    pub ride: Option<crate::model::Ride>,
    /// Health, food, experience, effects and attributes, as of the start of this tick.
    pub vitals: Vitals,
    /// Where the player respawns, if not at the world's spawn, as of the start of this tick.
    pub respawn: Option<crate::model::RespawnPoint>,
    /// What sits on the shoulders, as of the start of this tick.
    pub shoulders: crate::model::Shoulders,
    /// The counters, shared with the tick that counts them.
    pub statistics: Shared<Statistics>,
    /// The advancements, when this instance has them.
    pub advancements: Option<Shared<Box<dyn PlayerAdvancements>>>,
    /// The player's bobber, as of the start of this tick.
    pub line: Option<crate::model::FishingLine>,
    /// The player's waypoint on the locator bar, as of the start of this tick.
    pub waypoint: crate::model::PlayerWaypoint,
}

/// A change of a player's client, as a plugin asked for it.
#[derive(Debug, Clone, PartialEq)]
pub enum ClientOp {
    /// End the connection with a reason.
    Kick(Text),
    /// End the connection with a reason that the client may translate.
    Disconnect(crate::model::Message),
    /// Move the player within its world.
    Teleport {
        /// `[x, y, z]`.
        position: [f64; 3],
        /// `[yaw, pitch]`.
        rotation: [f32; 2],
    },
    /// A spectator's view through the entity with this UUID; `None` gives its own view back.
    Camera(Option<Uuid>),
    /// A new game mode, with its vanilla abilities.
    GameMode(GameMode),
    /// New abilities.
    Abilities(Abilities),
    /// Something to show the client that changes no state of the kernel: an action bar, a title.
    Show(PlayerCommand),
    /// Open a working station with no block.
    Station(Station),
    /// Open a written book with these pages.
    Book(Vec<Text>),
    /// Open the trade screen of a mob of the plugin, or change its offers.
    Trades(Box<crate::model::TradeMenu>),
    /// Open a sign editor with no sign in the world.
    SignEditor {
        /// The plugin that hears the answer.
        plugin: String,
        /// The plugin's number for the editor.
        number: u32,
        /// The four lines that the editor starts with.
        lines: Box<[Text; 4]>,
    },
    /// Play a sound that comes from another entity; the kernel names it when it applies.
    Sound(SoundSource, NamedSound),
    /// Draw the player's waypoint differently.
    Waypoint(Box<crate::model::WaypointIcon>),
    /// Change the player's body.
    Body(BodyChange),
    /// Put the player to sleep, wake it or set its respawn point.
    Rest(crate::kernel::RestChange),
    /// Unlock or lock a recipe of the player's recipe book.
    Recipe {
        /// Its name, or `*` for every recipe.
        name: String,
        /// Unlock it; else lock it.
        give: bool,
    },
    /// Set a statistic, or add to it.
    Statistic {
        /// What it counts.
        kind: StatType,
        /// Its key, such as `minecraft:jump`.
        key: String,
        /// The new value, or what to add.
        value: i32,
        /// Whether `value` is added.
        add: bool,
    },
    /// Grant or revoke an advancement.
    Advancement {
        /// `namespace:path`.
        id: String,
        /// One criterion; every one when `None`.
        criterion: Option<String>,
        /// False to revoke.
        grant: bool,
    },
    /// Tell the player's advancements of an eye of ender that flies towards this column.
    EnderEye([i32; 2]),
    /// Tell the player's advancements of a trade with the entity of this UUID.
    VillagerTrade {
        /// The entity, in the player's world.
        villager: Uuid,
        /// What the player got.
        item: DeedItem,
    },
    /// Start a bite on the player's line, with what the reel brings up; `None` ends it.
    Bite(Option<Box<crate::model::Baited>>),
}

impl Worlds {
    pub(super) fn player(&self, player: Handle) -> Result<EntityId, String> {
        self.handles
            .resolve(player)
            .ok_or_else(|| "not a live player handle".to_owned())
    }

    /// The handles of every player who is online.
    pub fn online(&self) -> Vec<Handle> {
        let dir = self.dir.read().ok();
        let players = dir.iter().flat_map(|d| d.player_client.iter());
        players.map(|(e, _)| self.handles.ensure(*e)).collect()
    }

    /// The client row of a player.
    ///
    /// # Errors
    ///
    /// A stale handle.
    pub fn client(&self, player: Handle) -> Result<ClientRow, String> {
        let entity = self.player(player)?;
        self.dir
            .read()
            .map_err(|_| lock_err())?
            .player_client
            .get(&entity)
            .cloned()
            .ok_or_else(|| "not a live player handle".to_owned())
    }

    /// Looks at a player's client row without a copy. `look` holds a lock: it asks no worlds.
    ///
    /// # Errors
    ///
    /// A stale handle.
    pub fn with_client<R>(
        &self,
        player: Handle,
        look: impl FnOnce(&ClientRow) -> R,
    ) -> Result<R, String> {
        let entity = self.player(player)?;
        self.dir
            .read()
            .map_err(|_| lock_err())?
            .player_client
            .get(&entity)
            .map(look)
            .ok_or_else(|| "not a live player handle".to_owned())
    }

    /// Asks for a change of a player's client.
    ///
    /// # Errors
    ///
    /// A stale handle, or a teleport to a position that is not finite.
    pub fn client_op(&self, by: &Sender<'_>, player: Handle, op: ClientOp) -> Result<(), String> {
        let entity = self.player(player)?;
        if let ClientOp::Teleport { position, rotation } = &op {
            let finite =
                position.iter().all(|v| v.is_finite()) && rotation.iter().all(|v| v.is_finite());
            if !finite {
                return Err("a teleport needs a finite position and rotation".to_owned());
            }
        }
        self.push(by, Op::Client { entity, op })
    }

    /// Completes what a player types, with the words that a plugin has, one a line.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub fn suggest(&self, by: &Sender<'_>, ticket: u32, words: String) -> Result<(), String> {
        let plugin = by.plugin.to_owned();
        self.push(
            by,
            Op::Suggest {
                plugin,
                ticket,
                words,
            },
        )
    }

    /// The client row of a player entity.
    pub(crate) fn client_of(&self, entity: EntityId) -> Option<ClientRow> {
        self.dir.read().ok()?.player_client.get(&entity).cloned()
    }

    /// Whether a player flies, without a copy of its row.
    pub(crate) fn flies(&self, entity: EntityId) -> bool {
        let dir = self.dir.read().ok();
        let row = dir.as_ref().and_then(|d| d.player_client.get(&entity));
        row.is_some_and(|c| c.abilities.flying)
    }

    /// Sets a player's client row, when the kernel applies a change.
    pub(crate) fn set_client(&self, entity: EntityId, f: impl FnOnce(&mut ClientRow)) {
        if let Ok(mut d) = self.dir.write()
            && let Some(row) = d.player_client.get_mut(&entity)
        {
            f(row);
        }
    }
}
