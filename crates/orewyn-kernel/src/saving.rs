//! Players come back where they left ([ADR-0152](../../../docs/adr/ADR-0152-player-data-in-the-vanilla-format.md)).
//!
//! The store reads and writes beside the ticks
//! ([ADR-3940](../../../docs/adr/ADR-3940-players-are-saved-beside-the-ticks.md)):
//! a tick hands it a copy of a player.

use std::collections::BTreeMap;

use crate::model::{GameMode, Notice, PlayerCommand, SavedPlayer, WorldInfo};
use orewyn_shared::world::plugin_data;
use uuid::Uuid;

use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::{ClientOp, PlayerWrite};

mod stores;

/// Ticks between two saves of the players who are online: five minutes, as vanilla.
const AUTOSAVE: u64 = 6000;
/// The most players that one tick copies for the periodic save, so that no tick is long.
const PER_TICK: usize = 4;

impl State {
    /// What the store has of a player who joins. A read that fails is
    /// logged, and the player joins as new.
    pub(crate) fn load_player(&self, uuid: Uuid) -> Option<SavedPlayer> {
        match self.player_settings.store.as_ref()?.load(uuid) {
            Ok(saved) => saved,
            Err(e) => {
                tracing::error!(
                    user.id = %uuid,
                    exception.message = %e,
                    "cannot read the player data"
                );
                None
            }
        }
    }

    /// Applies the values that plugins stored on players in this tick, one file write for
    /// each player.
    pub(crate) fn write_player_data(&mut self, writes: BTreeMap<Uuid, Vec<PlayerWrite>>) {
        let Some(store) = self.player_settings.store.clone() else {
            return;
        };
        for (uuid, writes) in writes {
            let mut saved = store.plugin_data(uuid);
            if matches!(saved, Ok(None)) {
                // A new player who is online has no file until its first save.
                self.save_uuid(uuid);
                saved = store.plugin_data(uuid);
            }
            let kept = saved.and_then(|saved| {
                let Some(before) = saved else {
                    return Ok(());
                };
                // The writes apply by plugin and not as they were asked, so each is checked
                // again, as for a chunk.
                let now = writes.iter().fold(before.clone(), |now, w| {
                    plugin_data::checked(&now, &w.plugin, &w.key, &w.entry)
                        .and_then(|value| plugin_data::with(&now, &w.key, value))
                        .unwrap_or(now)
                });
                if now == before {
                    return Ok(());
                }
                store.set_plugin_data(uuid, &now)
            });
            if let Err(e) = kept {
                tracing::error!(
                    user.id = %uuid,
                    exception.message = %e,
                    "cannot save what plugins stored on a player"
                );
            }
        }
    }

    fn save_player(&mut self, uuid: Uuid, entity: EntityId) {
        let Some(store) = self.player_settings.store.as_ref() else {
            return;
        };
        let Some(saved) = self.saved_now(entity) else {
            return;
        };
        let kept = store.save(uuid, &saved);
        if let Err(e) = kept.and_then(|()| self.save_advancements(entity)) {
            tracing::error!(user.id = %uuid, exception.message = %e, "cannot save the player data");
            self.health.players.insert(uuid);
            self.save_failed(1);
        } else {
            self.health.players.remove(&uuid);
        }
    }

    /// Saves one player, if online.
    pub(crate) fn save_uuid(&mut self, uuid: Uuid) {
        if let Some(&entity) = self.players.get(&uuid) {
            self.save_player(uuid, entity);
        }
    }

    /// Saves every player who is online.
    pub(crate) fn save_players(&mut self) {
        self.health.due.clear();
        let online: Vec<_> = self.players.iter().map(|(&u, &e)| (u, e)).collect();
        for (uuid, entity) in online {
            self.save_player(uuid, entity);
        }
    }

    /// Saves what a stop saves, between a `saving` and a `saved` notification,
    /// and returns what was not written besides chunks and players.
    pub(crate) fn save_all(&mut self) -> Vec<String> {
        let _save = tracing::info_span!(parent: None, "minecraft.save").entered();
        self.finish_backup();
        self.notify(Notice::Saving);
        self.save_players();
        self.flush_player_files();
        self.flush_chunks();
        let mut failed = self.save_clocks();
        failed.extend(self.save_borders());
        failed.extend(self.save_weather());
        failed.extend(self.save_tickets());
        failed.extend(self.save_values());
        failed.extend(self.save_maps());
        failed.extend(self.save_command_storage());
        failed.extend(self.save_scoreboard());
        failed.extend(self.checkpoint_pregeneration());
        self.watch_saves();
        self.notify(Notice::Saved);
        failed
    }

    /// A save on request; false if something was not saved.
    pub(crate) fn save_now(&mut self) -> bool {
        let failed = self.save_all();
        self.unsaved(failed).is_empty()
    }

    /// Whether the worlds are saved between ticks.
    pub(crate) fn autosaves(&self) -> bool {
        self.commands.access.live().world.autosave()
    }

    /// Announces the periodic save of this tick, if one is due.
    pub(crate) fn begin_autosave(&self) -> bool {
        if !self.autosaves() {
            return false;
        }
        let players = self.player_settings.store.is_some() && self.tick.is_multiple_of(AUTOSAVE);
        let due = players || self.chunks.values().any(WorldChunks::saves_next_tick);
        if due {
            self.notify(Notice::Saving);
        }
        due
    }

    /// Ends what [`Self::begin_autosave`] announced.
    pub(crate) fn end_autosave(&self, due: bool) {
        if due {
            self.notify(Notice::Saved);
        }
    }

    /// Saves a few players in each tick, from the tick that the periodic save is due.
    pub(crate) fn autosave_players(&mut self) {
        if self.autosaves() && self.tick.is_multiple_of(AUTOSAVE) {
            self.retry_player_files();
            self.health.due = self.players.keys().copied().collect();
        }
        for _ in 0..PER_TICK {
            let Some(uuid) = self.health.due.pop_front() else {
                return;
            };
            self.save_uuid(uuid);
        }
    }

    /// Puts a player who has joined the default world where it left: its
    /// world, game mode and position.
    pub(crate) fn restore_player(&mut self, entity: EntityId, saved: &SavedPlayer) {
        let here = self.worlds.default_world().to_owned();
        let row = self.worlds.row(&saved.dimension);
        let known = row.is_some();
        if let Some(row) = row
            && saved.dimension != here
        {
            self.enter_world(entity, &saved.dimension);
            let info = WorldInfo {
                id: saved.dimension.clone(),
                spawn: row.spawn,
                rotation: row.rotation,
            };
            self.send_command(entity, PlayerCommand::Respawn(info));
        }
        self.set_waypoint_icon(entity, saved.waypoint.clone());
        self.worlds.set_client(entity, |row| {
            row.post_effects.clone_from(&saved.post_effects);
        });
        self.entities.tags.load(entity, &saved.tags);
        self.restore_attributes(entity, &saved.attributes);
        self.restore_effects(entity, &saved.effects, saved.absorption);
        // After the attributes and the effects, which may raise the maximum.
        self.restore_health(entity, saved.health);
        self.rest
            .restore_point(entity, saved.respawn.as_deref().cloned());
        // A spectator is the mode a client starts in.
        if saved.mode != GameMode::Spectator {
            self.apply_client(entity, ClientOp::GameMode(saved.mode));
        } else if self.is_hardcore(&saved.dimension) {
            self.deaths.put_out(entity);
        }
        if saved.flying
            && let Some(mut abilities) = self.worlds.with_row(entity, |c| c.abilities)
            && abilities.may_fly
            && !abilities.flying
        {
            abilities.flying = true;
            self.apply_client(entity, ClientOp::Abilities(abilities));
        }
        // A world that is gone leaves the player at the spawn point.
        if known {
            self.apply_client(
                entity,
                ClientOp::Teleport {
                    position: saved.position,
                    rotation: saved.rotation,
                },
            );
        }
    }
}
