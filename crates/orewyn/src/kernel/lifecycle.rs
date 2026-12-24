//! The life of worlds, copies and players in worlds: loading and unloading
//! worlds, starting their copies, moving players, applying the changes that
//! plugins asked for.

mod fetch;
mod requests;

use crate::model::{PlayerCommand, WorldInfo};
use crate::plugin::contracts::Handle;
use crate::plugin::{Scope, WorldSelect};

use crate::kernel::plugin::{ScopeContext, WorldEvent};
use crate::kernel::slot::PluginSlot;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The event of a player entering a world.
pub const ENTERED: &str = "orewyn:world/player-entered";
/// The event of a player leaving a world.
pub const LEFT: &str = "orewyn:world/player-left";

impl State {
    pub(crate) fn raise(&mut self, event: &'static str, player: Handle, world: &str, other: &str) {
        // A player that leaves is still in the partition of the last tick.
        let region = if event == LEFT {
            self.region_of_handle(player)
        } else {
            None
        };
        self.pending_events.push(WorldEvent {
            event,
            player,
            world: world.to_owned(),
            region,
            other: other.to_owned(),
            entity: None,
        });
    }

    /// Loads a world, then starts the copies of the plugins enabled in it.
    pub(crate) fn load_world(&mut self, info: &WorldInfo, persistent: bool) {
        self.worlds.add_world(&info.id, info.spawn, persistent);
        self.store.touch_layout();
        let handle = self.handles.ensure_world(&info.id);
        let context = ScopeContext {
            scope: Scope::World,
            world: info.id.clone(),
            handle,
            region: None,
        };
        let mut skipped = Vec::new();
        for wp in self
            .world_plugins
            .iter()
            .filter(|w| w.on && w.scope == Scope::World && w.select.selects(&info.id))
        {
            let copies = self.slots.iter().filter(|s| s.world.is_some()).count();
            if copies >= self.cfg.max_copies {
                skipped.push(wp.manifest.id.to_string());
                continue;
            }
            match wp.factory.start(&context) {
                Ok(instance) => {
                    let mut slot = PluginSlot::new(wp.manifest.clone(), instance);
                    slot.world = Some(info.id.clone());
                    slot.select = WorldSelect::Patterns(vec![info.id.clone()]);
                    let at = self.slots.partition_point(|s| {
                        (s.id(), s.world.as_deref()) < (&wp.manifest.id, Some(info.id.as_str()))
                    });
                    self.slots.insert(at, slot);
                }
                Err(e) => {
                    tracing::error!(plugin = %wp.manifest.id, world = %info.id, "the copy did not start: {e}");
                }
            }
        }
        if !skipped.is_empty() {
            tracing::warn!(world = %info.id, "`plugin-limits.max-copies` is {}; the world runs without a copy of {}", self.cfg.max_copies, skipped.join(", "));
        }
        tracing::info!(world = %info.id, persistent, "world loaded");
    }

    /// Gives the plugin worlds what they need of the kernel's settings.
    pub(crate) fn share_settings(&self) {
        self.worlds
            .set_physics(self.player_settings.physics.clone());
        self.share_item_data();
    }

    /// Loads the worlds of the config.
    pub(crate) fn load_persistent(&mut self, set: &crate::model::WorldSet) {
        for w in &set.worlds {
            self.load_world(w, true);
        }
    }

    /// Unloads a temporary world: its players leave, its copies end, it goes.
    pub(crate) fn unload_world(&mut self, id: &str) {
        let default = self.worlds.default_world().to_owned();
        for entity in self.worlds.players_in(id) {
            self.move_player(entity, &default);
        }
        self.slots.retain_mut(|s| {
            let ends = s.world.as_deref() == Some(id);
            if ends {
                s.instance.disabled();
            }
            !ends
        });
        self.inboxes.retain(|(_, w, _), msgs| {
            if w == id && !msgs.is_empty() {
                tracing::warn!(
                    world = id,
                    "{} bus messages dropped: the world unloaded",
                    msgs.len()
                );
            }
            w != id
        });
        self.worlds.drop_timers(|(_, w)| w == id);
        self.worlds.remove_world(id);
        self.npcs.unload(id);
        self.tracking.unload(id);
        self.drop_entities(id);
        self.worlds.forget_npcs(|k| k.world == id);
        self.unload_chunks(id);
        self.store.touch_layout();
        tracing::info!(world = id, "world unloaded");
    }

    /// Puts a joining player in the default world.
    pub(crate) fn enter_default(&mut self, entity: EntityId) {
        let world = self.worlds.default_world().to_owned();
        self.members.insert(entity, world.clone());
        self.worlds.place(entity, &world);
        self.set_world_component(entity, &world);
        let player = self.handles.ensure(entity);
        self.raise(ENTERED, player, &world, "");
    }

    /// The region that a message to `(world, key)` reaches, after this tick's merges.
    pub(crate) fn absorbed_into(&self, world: &str, key: u64) -> u64 {
        let mut at = key;
        while let Some(next) = self.absorbed.get(&(world.to_owned(), at)) {
            if *next == at {
                break;
            }
            at = *next;
        }
        at
    }

    /// Puts a player at the spawn point of its world.
    pub(crate) fn place_at_spawn(&mut self, entity: EntityId) {
        let spawn = self
            .members
            .get(&entity)
            .and_then(|w| self.worlds.row(w))
            .map_or((0.5, 64.0, 0.5), |r| r.spawn);
        self.set_position(entity, crate::kernel::partition::Position::at(spawn));
        // The world may be another one, at the same coordinates.
        self.parts.touch();
    }

    /// Takes a leaving player out of its world.
    pub(crate) fn leave(&mut self, entity: EntityId) {
        self.forget_rest(entity);
        self.entities.drops.forget(entity);
        if let Some(world) = self.members.remove(&entity) {
            let player = self.handles.ensure(entity);
            self.raise(LEFT, player, &world, "");
        }
        self.worlds.forget(entity);
        self.portals.forget(entity);
        self.deaths.forget(entity);
        self.parts.touch();
    }

    /// Makes a player a member of a world.
    pub(crate) fn enter_world(&mut self, entity: EntityId, world: &str) {
        self.members.insert(entity, world.to_owned());
        // The client of a new world has none of the fake blocks of the old one.
        self.fakes.forget(entity);
        // The client of a new world starts its attributes over.
        if let Some(inventory) = self.inventories.players.get_mut(&entity) {
            inventory.attributes.clear();
        }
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
        // A dead player cannot be taken along: the new world would end its death screen.
        if self.deaths.is_dead(entity) {
            self.respawn(entity);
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
        self.cameras.remove(&entity);
        let player = self.handles.ensure(entity);
        self.raise(LEFT, player, &from, to);
        self.enter_world(entity, to);
        self.place_at_spawn(entity);
        self.raise(ENTERED, player, to, &from);
        if self.clients.contains_key(&entity) {
            let info = WorldInfo {
                id: to.to_owned(),
                spawn: row.spawn,
            };
            self.send_command(entity, PlayerCommand::Respawn(info));
            // A respawn empties the bar of the client, so it is sent again.
            self.send_experience(entity);
            self.send_vitals(entity);
        }
        self.enter_game_mode(entity);
        self.show_difficulty(entity);
    }

    /// Queues a command for a player's client (and the replay tap); whether it was queued.
    pub(crate) fn send_command(&mut self, entity: EntityId, command: PlayerCommand) -> bool {
        self.tee(|| format!("command {entity:?} {command:?}"));
        self.send_unrecorded(entity, command)
    }
}
