//! Players are entities while they are connected.

use loam_model::{ClientChange, EdgeEvent, Input};

use crate::players::{
    CONNECTION, CONNECTION_SIZE, POSITION, POSITION_SIZE, PROFILE, PROFILE_SIZE, connection_row,
    profile_row,
};
use crate::store::EntityId;
use crate::tick::State;

impl State {
    /// Defines the host components.
    pub(crate) fn define_host_components(&mut self) {
        for (name, size) in [
            (PROFILE, PROFILE_SIZE),
            (CONNECTION, CONNECTION_SIZE),
            (crate::players::WORLD, 8),
            (POSITION, POSITION_SIZE),
        ] {
            if let Err(e) = self.store.define(name, size) {
                tracing::error!("cannot define {name}: {e}");
            }
        }
        let manifests = self
            .slots
            .iter()
            .map(|s| &s.manifest)
            .chain(self.world_plugins.iter().map(|w| &w.manifest));
        for m in manifests {
            for (name, def) in &m.components {
                if let Err(e) = self.store.define(name, def.size as usize) {
                    tracing::error!(plugin = %m.id, "cannot define {name}: {e}");
                }
            }
        }
    }

    /// Applies the joins and leaves that the edge queued since the last tick.
    pub(crate) fn apply_presence(&mut self) {
        for event in self.events.drain_presence() {
            match event {
                EdgeEvent::Joined {
                    profile,
                    connection,
                    saved,
                    commands,
                } => {
                    // The old connection of the same player is saved before it is read.
                    self.save_uuid(profile.uuid);
                    let saved = saved.or_else(|| self.load_player(profile.uuid));
                    self.note(|| Input::Joined {
                        profile: profile.clone(),
                        connection: connection.clone(),
                        saved: saved.clone(),
                    });
                    if let Some(old) = self.players.remove(&profile.uuid) {
                        // The edge ends the old connection first; this is a late leave.
                        self.leave(old);
                        self.clients.remove(&old);
                        self.handles.release(old);
                        self.parts.forget(old);
                        self.actions.forget(old);
                        self.bodies.remove(&old);
                        self.store.despawn(old);
                    }
                    let entity = self.store.spawn();
                    let _ = self.store.set(entity, PROFILE, &profile_row(&profile));
                    let row = connection_row(&connection, self.tick);
                    let _ = self.store.set(entity, CONNECTION, &row);
                    let _ = self.handles.ensure(entity);
                    self.players.insert(profile.uuid, entity);
                    self.clients.insert(entity, commands);
                    self.reserved.remove(&profile.uuid);
                    self.enter_default(entity);
                    self.worlds.set_client(entity, |r| {
                        r.info = connection.client.clone();
                        r.operator = connection.operator;
                    });
                    self.place_at_spawn(entity);
                    if let Some(saved) = &saved {
                        self.restore_player(entity, saved);
                    } else {
                        self.enter_game_mode(entity);
                    }
                    let player = self.handles.ensure(entity);
                    self.pending_joins
                        .push(crate::events::wire::JoinInfo { player, profile });
                }
                EdgeEvent::Client { uuid, change } => {
                    self.note(|| Input::Client {
                        uuid,
                        change: change.clone(),
                    });
                    if let Some(entity) = self.players.get(&uuid).copied() {
                        self.apply_change(entity, change);
                    }
                }
                EdgeEvent::Left { uuid } => {
                    self.note(|| Input::Left { uuid });
                    self.reserved.remove(&uuid);
                    self.save_uuid(uuid);
                    if let Some(entity) = self.players.remove(&uuid) {
                        self.leave(entity);
                        self.clients.remove(&entity);
                        self.handles.release(entity);
                        self.parts.forget(entity);
                        self.actions.forget(entity);
                        self.bodies.remove(&entity);
                        self.store.despawn(entity);
                    }
                }
            }
        }
    }

    /// A change that the client told the edge about.
    fn apply_change(&mut self, entity: EntityId, change: ClientChange) {
        match change {
            ClientChange::Latency(ms) => {
                self.worlds.set_client(entity, |r| r.latency = Some(ms));
            }
            ClientChange::Info(info) => self.worlds.set_client(entity, |r| r.info = info),
            ClientChange::Flying(f) => self.worlds.set_client(entity, |r| {
                r.abilities.flying = f && r.abilities.may_fly;
            }),
            ClientChange::Sneaking(on) => self.body(entity).stance.sneaking = on,
            ClientChange::Sprinting(on) => self.body(entity).stance.sprinting = on,
            ClientChange::Gliding => self.body(entity).stance.gliding = true,
        }
    }

    pub(crate) fn body(&mut self, entity: EntityId) -> &mut crate::tracking::Body {
        self.bodies.entry(entity).or_default()
    }
}
