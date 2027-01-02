//! What plugins read and change about a player's client: its mode, abilities, kicks, teleports
//! ([ADR-0089](../../../../docs/adr/ADR-0089-host-clients-and-the-setback-rule.md)).
//!
//! Reads answer from the directory as of the last applied change. Changes are queued like
//! every other request and applied after the plugin calls of a tick.

mod client_op;
mod shared;
mod sound;
pub use client_op::{ClientOp, Facing, PostEffectChange, ViewAsk};
pub(super) use shared::Changes;
pub use shared::Shared;
pub use sound::SoundSource;

use crate::model::{
    Abilities, ClientInfo, GameMode, PlayerAdvancements, SignedSkin, Stance, Vitals,
    statistics::Statistics,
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
    /// The address that the player connected from.
    pub address: Option<std::net::IpAddr>,
    /// The name that a plugin has others see in its place.
    pub nickname: Option<String>,
    /// The skin that a plugin has others see in place of its own.
    pub shown_skin: Option<SignedSkin>,
    /// The game mode.
    pub mode: GameMode,
    /// The abilities.
    pub abilities: Abilities,
    /// What the client said about itself.
    pub info: ClientInfo,
    /// The chunks around the player that it is streamed.
    pub view_distance: u32,
    /// The round trip of the last keep-alive in milliseconds; `None` before the first.
    pub latency: Option<u32>,
    /// The operator level, 0 for none.
    pub operator: u8,
    /// What plugins allow and deny to the player.
    pub permissions: std::sync::Arc<super::PlayerPermissions>,
    /// The movement keys that the client holds, as it last said.
    pub keys: crate::model::HeldKeys,
    /// What the body does, as of the start of this tick.
    pub stance: Stance,
    /// Where the feet are, as of the start of this tick.
    pub position: [f64; 3],
    /// `[yaw, pitch]` of where the player looks, as of the start of this tick.
    pub rotation: [f32; 2],
    /// What the player sits on, as of the start of this tick.
    pub ride: Option<crate::model::Ride>,
    /// What it views through as a spectator.
    pub camera: Option<Uuid>,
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
    /// The names of the recipes that the player has unlocked.
    pub recipes: std::sync::Arc<std::collections::BTreeSet<String>>,
    /// The post effects on the player's screen, in the order they were added.
    pub post_effects: Vec<String>,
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

    /// The address of the player online with this name.
    #[must_use]
    pub fn address_of(&self, name: &str) -> Option<std::net::IpAddr> {
        let Ok(dir) = self.dir.read() else {
            return None;
        };
        let mut rows = dir.player_client.values();
        rows.find(|r| r.name.eq_ignore_ascii_case(name))?.address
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

    /// A copy of the client row of a player entity. A caller that needs only a part of it
    /// takes [`Self::with_row`]: a copy costs much in a tick.
    pub(crate) fn client_of(&self, entity: EntityId) -> Option<ClientRow> {
        self.with_row(entity, ClientRow::clone)
    }

    /// Reads the client row of a player entity without a copy of it. `read` must not use the
    /// directory again.
    pub(crate) fn with_row<T>(
        &self,
        entity: EntityId,
        read: impl FnOnce(&ClientRow) -> T,
    ) -> Option<T> {
        self.dir.read().ok()?.player_client.get(&entity).map(read)
    }

    /// Whether a player flies, without a copy of its row.
    pub(crate) fn flies(&self, entity: EntityId) -> bool {
        self.with_row(entity, |c| c.abilities.flying) == Some(true)
    }

    /// Has the changes of a row's progress heard.
    pub(super) fn watch_progress(&self, entity: EntityId, row: &ClientRow) {
        let changes = &self.progress.changes;
        row.statistics.watch(entity, changes);
        if let Some(advancements) = &row.advancements {
            advancements.watch(entity, changes);
        }
    }

    /// The players whose rows were set since the last call.
    pub(crate) fn take_touched(&self, into: &mut std::collections::BTreeSet<EntityId>) {
        if let Ok(mut d) = self.dir.write() {
            into.append(&mut d.touched);
        }
    }

    /// Sets a player's client row, when the kernel applies a change.
    pub(crate) fn set_client(&self, entity: EntityId, f: impl FnOnce(&mut ClientRow)) {
        let Ok(mut dir) = self.dir.write() else {
            return;
        };
        let d = &mut *dir;
        if let Some(row) = d.player_client.get_mut(&entity) {
            let before = (row.statistics.clone(), row.advancements.clone());
            f(row);
            d.touched.insert(entity);
            if before != (row.statistics.clone(), row.advancements.clone()) {
                self.watch_progress(entity, row);
            }
        }
    }
}
