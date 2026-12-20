//! The life of worlds, copies and players in worlds: loading and unloading
//! worlds, starting their copies, moving players, applying the changes that
//! plugins asked for.

use loam_contracts::Handle;
use loam_model::{PlayerCommand, WorldInfo};
use loam_plugin::{Scope, WorldSelect};

use crate::plugin::{BusMessage, ScopeContext, WorldEvent};
use crate::slot::PluginSlot;
use crate::store::EntityId;
use crate::tick::State;
use crate::worlds::Op;

/// The event of a player entering a world.
pub const ENTERED: &str = "loam:world/player-entered";
/// The event of a player leaving a world.
pub const LEFT: &str = "loam:world/player-left";

impl State {
    fn raise(&mut self, event: &'static str, player: Handle, world: &str, other: &str) {
        self.pending_events.push(WorldEvent {
            event,
            player,
            world: world.to_owned(),
            other: other.to_owned(),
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
        };
        let mut skipped = Vec::new();
        for wp in self
            .world_plugins
            .iter()
            .filter(|w| w.on && w.select.selects(&info.id))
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

    /// Unloads a temporary world: players go to the default world first,
    /// then its copies end, then the world goes.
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
        self.inboxes.retain(|(_, w), msgs| {
            if w == id && !msgs.is_empty() {
                tracing::warn!(
                    world = id,
                    "{} bus messages dropped: the world unloaded",
                    msgs.len()
                );
            }
            w != id
        });
        self.worlds.remove_world(id);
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

    /// Takes a leaving player out of its world.
    pub(crate) fn leave(&mut self, entity: EntityId) {
        if let Some(world) = self.members.remove(&entity) {
            let player = self.handles.ensure(entity);
            self.raise(LEFT, player, &world, "");
        }
        self.worlds.forget(entity);
    }

    fn set_world_component(&mut self, entity: EntityId, world: &str) {
        let handle = self.handles.ensure_world(world);
        let _ = self
            .store
            .set(entity, crate::players::WORLD, &handle.to_bytes());
        self.store.touch_layout();
    }

    /// Moves a player between worlds: `left`, then `entered`, then the client's respawn.
    pub(crate) fn move_player(&mut self, entity: EntityId, to: &str) {
        let Some(from) = self.members.get(&entity).cloned() else {
            return;
        };
        let Some(row) = self.worlds.row(to) else {
            return;
        };
        if from == to {
            return;
        }
        let player = self.handles.ensure(entity);
        self.raise(LEFT, player, &from, to);
        self.members.insert(entity, to.to_owned());
        self.worlds.place(entity, to);
        self.set_world_component(entity, to);
        self.raise(ENTERED, player, to, &from);
        if self.clients.contains_key(&entity) {
            let info = WorldInfo {
                id: to.to_owned(),
                spawn: row.spawn,
            };
            self.send_command(entity, PlayerCommand::Respawn(info));
        }
    }

    /// Queues a command for a player's client and tees it to the replay tap.
    fn send_command(&mut self, entity: EntityId, command: PlayerCommand) {
        self.tee(|| format!("command {entity:?} {command:?}"));
        if let Some(tx) = self.clients.get(&entity)
            && tx.try_send(command).is_err()
        {
            tracing::warn!("a player's command queue is full; a command was dropped");
        }
    }

    /// Applies what plugins asked for in this tick, then delivers the bus
    /// messages to the copies for the next tick.
    pub(crate) fn apply_requests(&mut self) {
        let (ops, mut bus) = self.worlds.take();
        for op in ops {
            match op {
                Op::Create { id, spawn } => {
                    if self.worlds.row(&id).is_some() {
                        self.worlds.drop_pending(&id);
                    } else {
                        self.load_world(&WorldInfo { id, spawn }, false);
                    }
                }
                Op::Unload { id } => {
                    if self.worlds.row(&id).is_some_and(|r| !r.persistent) {
                        self.unload_world(&id);
                    }
                }
                Op::Move { entity, world } => self.move_player(entity, &world),
                Op::Message { entity, text } => {
                    if self.clients.contains_key(&entity) {
                        self.send_command(entity, PlayerCommand::Message(text));
                    }
                }
            }
        }
        crate::worlds::sort_bus(&mut bus);
        for m in bus {
            let live = self.slots.iter().any(|s| {
                s.on && s.id().as_str() == m.plugin && s.world.as_deref() == Some(m.to.as_str())
            });
            if live {
                self.inboxes
                    .entry((m.plugin, m.to))
                    .or_default()
                    .push(BusMessage {
                        from: m.from,
                        seq: m.seq,
                        payload: m.payload,
                    });
            } else {
                tracing::warn!(plugin = %m.plugin, world = %m.to, "a bus message was dropped: no copy runs there");
            }
        }
    }
}
