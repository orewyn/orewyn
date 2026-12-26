//! What plugins read and change about a player's client: the game mode and
//! abilities, kicks and teleports
//! ([ADR 0111](../../../../docs/adr/0111-host-clients-and-the-setback-rule.md)).
//!
//! Reads answer from the directory as of the last applied change. Changes
//! are queued like every other request and applied after the plugin calls
//! of a tick.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::model::statistics::{StatType, Statistics};
use crate::model::{
    Abilities, BodyChange, ClientInfo, GameMode, NamedSound, PlayerAdvancements, PlayerCommand,
    Stance, Station, Text, Vitals,
};
use crate::plugin::contracts::Handle;

use super::{Op, Sender, Worlds, lock_err};
use crate::kernel::store::EntityId;

/// What the kernel knows about a player's client.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClientRow {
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
    /// What the player sits on, as of the start of this tick.
    pub ride: Option<crate::model::Ride>,
    /// Health, food, experience, effects and attributes, as of the start of
    /// this tick.
    pub vitals: Vitals,
    /// The counters, shared with the tick that counts them.
    pub statistics: Shared<Statistics>,
    /// The advancements, when this instance has them.
    pub advancements: Option<Shared<Box<dyn PlayerAdvancements>>>,
}

/// What the kernel changes and plugins read, without a copy each tick.
#[derive(Default)]
pub struct Shared<T>(Arc<Mutex<T>>);

impl<T> std::fmt::Debug for Shared<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Shared")
    }
}

impl<T> Shared<T> {
    /// Takes `value` over.
    pub fn new(value: T) -> Self {
        Self(Arc::new(Mutex::new(value)))
    }

    /// The value. Held for one read or one change.
    pub fn lock(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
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
    /// A new game mode, with its vanilla abilities.
    GameMode(GameMode),
    /// New abilities.
    Abilities(Abilities),
    /// Something to show the client that changes no state of the kernel:
    /// an action bar, a title.
    Show(PlayerCommand),
    /// Open a working station with no block.
    Station(Station),
    /// Open a written book with these pages.
    Book(Vec<Text>),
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
    /// Change the player's body.
    Body(BodyChange),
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
}

/// The entity a sound comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum SoundSource {
    /// A player.
    Player(EntityId),
    /// The plugin's NPC with this number, in the listener's world.
    Npc {
        /// The plugin.
        plugin: String,
        /// Its number for the NPC.
        number: u32,
    },
}

impl Worlds {
    pub(super) fn player(&self, player: Handle) -> Result<EntityId, String> {
        self.handles
            .resolve(player)
            .ok_or_else(|| "not a live player handle".to_owned())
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

    /// Looks at the client row of a player, without copying it. `look` runs under the
    /// lock of the directory, so it must not ask the worlds again.
    ///
    /// # Errors
    ///
    /// A stale handle.
    pub(crate) fn with_client<R>(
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

    /// Says something to the command of the console or RCON with this number.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub fn console_answer(
        &self,
        by: &Sender<'_>,
        console: u32,
        text: String,
    ) -> Result<(), String> {
        self.push(by, Op::ConsoleAnswer { console, text })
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
