//! The life of worlds and players in worlds: loading and unloading worlds,
//! moving players, applying the changes that plugins asked for.

mod fetch;
mod operate;
mod requests;

use crate::model::{PlayerCommand, SpectateEndReason, WorldInfo};
use orewyn_contracts::contracts::Handle;
use orewyn_contracts::logs::{self, Quote};

use crate::kernel::changes::pushed;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::events::wire::Change;
use crate::kernel::plugin::WorldEvent;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::world_events;

/// The event of a player entering a world.
pub const ENTERED: &str = "orewyn:world/player-entered";
/// The event of a player leaving a world.
pub const LEFT: &str = "orewyn:world/player-left";

impl State {
    /// Raises an event of `player` in `world`, if a plugin hears it.
    pub(crate) fn raise(&mut self, event: &'static str, player: Handle, world: &str, other: &str) {
        if !self.watched(event) {
            return;
        }
        self.pending_events.push(WorldEvent {
            event,
            player,
            world: world.to_owned(),
            other: other.to_owned(),
            entity: None,
            chunk: None,
        });
    }

    /// Raises an event of `world` with no player, if a plugin hears it.
    pub(crate) fn raise_world(&mut self, event: &'static str, world: &str) {
        if self.watched(event) {
            self.pending_events
                .push(world_events::of(event, world, None));
        }
    }

    /// Loads a world.
    pub(crate) fn load_world(&mut self, info: &WorldInfo, persistent: bool) {
        self.list_world(info, persistent);
        self.load_values(&info.id);
        self.store.touch_layout();
        if let Some(id) = logs::quote(&self.asked.by, Quote::Report, &info.id) {
            tracing::info!(
                minecraft.world.id = %id,
                minecraft.world.persistent = persistent,
                "world loaded"
            );
        }
        self.work_out_critical();
        self.raise_world(world_events::LOADED, &info.id);
    }

    /// Gives the plugin worlds what they need of the kernel's settings.
    pub(crate) fn share_settings(&self) {
        self.worlds
            .set_physics(self.player_settings.physics.clone());
        self.worlds.set_names(&self.commands);
        self.share_item_data();
        self.worlds
            .set_game_tests(self.player_settings.tests.clone());
        self.worlds
            .set_player_store(self.player_settings.store.clone());
    }

    /// Loads the worlds of the config.
    pub(crate) fn load_persistent(&mut self, set: &crate::model::WorldSet) {
        for w in &set.worlds {
            self.load_world(w, true);
        }
    }

    /// Puts a joining player in the default world.
    pub(crate) fn enter_default(&mut self, entity: EntityId) {
        let world = self.worlds.default_world().to_owned();
        self.members.insert(entity, world.clone());
        self.worlds.place(entity, &world);
        self.set_world_component(entity, &world);
        self.relist_players();
        let player = self.handles.ensure(entity);
        self.raise(ENTERED, player, &world, "");
    }

    /// Puts a player at the spawn point of its world.
    pub(crate) fn place_at_spawn(&mut self, entity: EntityId) {
        let spawn = self
            .members
            .get(&entity)
            .and_then(|w| self.worlds.row(w))
            .map_or((0.5, 64.0, 0.5), |r| r.spawn);
        self.set_position(entity, crate::kernel::region::Position::at(spawn));
        // The world may be another one, at the same coordinates.
        self.activity.touch();
    }

    /// Takes a leaving player out of its world.
    pub(crate) fn leave(&mut self, entity: EntityId) {
        self.forget_rest(entity);
        self.vibrations.forget(entity);
        self.entities.riding.dismount(entity);
        self.entities.riding.forget_unspawned(entity);
        self.forget_spread(entity);
        self.rules.forget_player(entity);
        self.play.views.forget(entity);
        self.entities.drops.forget(entity);
        self.acts.forget(entity);
        if let Some(world) = self.members.remove(&entity) {
            let player = self.handles.ensure(entity);
            self.raise(LEFT, player, &world, "");
        }
        self.relist_players();
        self.worlds.forget(entity);
        self.portals.forget(entity);
        self.deaths.forget(entity);
        self.activity.touch();
    }

    /// Makes a player a member of a world.
    pub(crate) fn enter_world(&mut self, entity: EntityId, world: &str) {
        self.members.insert(entity, world.to_owned());
        self.relist_players();
        self.play.floating.remove(&entity);
        self.fakes.forget(entity);
        // The respawn drops the client's chunks. A world that unloads takes the last chunks
        // with it, so the stream of chunks cannot be left to notice the move.
        self.streams.remove(&entity);
        if let Some(inventory) = self.inventories.players.get_mut(&entity) {
            inventory.forget_told_attributes();
        }
        self.overtake_changes(entity);
        self.worlds.place(entity, world);
        self.set_world_component(entity, world);
        // The client of another world starts without effects and attributes.
        self.show_effects_again(entity);
    }

    fn set_world_component(&mut self, entity: EntityId, world: &str) {
        let handle = self.handles.ensure_world(world);
        let _ = self
            .store
            .set(entity, crate::kernel::players::WORLD, &handle.to_bytes());
        self.store.touch_layout();
    }

    /// Moves a player between worlds: `left`, then `entered`, then the client's respawn.
    pub(crate) fn move_player(&mut self, entity: EntityId, to: &str) {
        self.change_world(entity, to, false);
    }

    /// [`Self::move_player`], which with `seamless` spares the client the loading screen
    /// ([ADR-3253](../../../docs/adr/ADR-3253-plugins-change-worlds-with-no-loading-screen.md)).
    pub(crate) fn change_world(&mut self, entity: EntityId, to: &str, seamless: bool) {
        // A dead player cannot be taken along: the new world would end its death screen.
        if self.deaths.is_dead(entity) {
            self.revive(entity);
        }
        // Its bed is still loading: it moves once it is back.
        if self.deaths.is_dead(entity) {
            return;
        }
        let Some(from) = self.members.get(&entity).cloned() else {
            return;
        };
        let Some(row) = self.worlds.row(to) else {
            return;
        };
        if from == to {
            return;
        }
        self.close_screen(entity, true);
        self.portals.forget(entity);
        self.forget_fall(entity);
        // The respawn of the new world gives the client its own view.
        if let Some(camera) = self.cameras.remove(&entity) {
            let why = SpectateEndReason::Teleport;
            self.report(entity, Change::SpectateEnd(camera.target, why));
        }
        let player = self.handles.ensure(entity);
        self.raise(LEFT, player, &from, to);
        self.enter_world(entity, to);
        self.place_at_spawn(entity);
        self.raise(ENTERED, player, to, &from);
        if self.clients.contains_key(&entity) {
            let info = WorldInfo {
                id: to.to_owned(),
                spawn: row.spawn,
                rotation: row.rotation,
            };
            let command = if seamless {
                PlayerCommand::MoveSeamlessly(info)
            } else {
                PlayerCommand::Respawn(info)
            };
            self.send_command(entity, command);
            // A respawn empties the bar of the client, so it is sent again.
            self.send_experience(entity);
            self.send_vitals(entity);
            self.send_post_effects(entity);
        }
        self.enter_game_mode(entity);
        self.show_difficulty(entity);
    }

    /// Queues a command for a player's client (and the replay tap); whether it was queued.
    pub(crate) fn send_command(&mut self, entity: EntityId, command: PlayerCommand) -> bool {
        self.tee(|| format!("command {entity:?} {command:?}"));
        let push = pushed(&command);
        let sent = self.send_noted(entity, command);
        if let Some(push) = push.filter(|_| sent) {
            self.report(entity, push);
        }
        sent
    }

    /// Puts a loading world into the directory that plugins read.
    pub(crate) fn list_world(&self, info: &WorldInfo, persistent: bool) {
        self.worlds
            .add_world(&info.id, info.spawn, info.rotation, persistent);
        let chunks = self.chunks.get(&info.id);
        let seed = chunks.map_or(0, WorldChunks::seed);
        self.worlds.set_seed(&info.id, seed);
    }
}
