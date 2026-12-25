//! Players are entities while they are connected.

mod change;

use crate::model::{
    ConnectionInfo, EdgeEvent, Input, Notice, PlayerCommand, PlayerProfile, SavedPlayer,
};
use tokio::sync::oneshot;
use uuid::Uuid;

use crate::kernel::CLUSTER_SENDER;
use crate::kernel::players::{
    CONNECTION, CONNECTION_SIZE, POSITION, POSITION_SIZE, PROFILE, PROFILE_SIZE, connection_row,
    profile_row,
};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::Job;

impl State {
    /// Defines the host components.
    pub(crate) fn define_host_components(&mut self) {
        for (name, size) in [
            (PROFILE, PROFILE_SIZE),
            (CONNECTION, CONNECTION_SIZE),
            (crate::kernel::players::WORLD, 8),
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

    /// Runs a line of standard input or RCON.
    fn console_event(&mut self, line: &str, answer: Option<oneshot::Sender<String>>) {
        // Only RCON waits for what its line says.
        let rcon = answer.is_some();
        self.note(|| {
            if rcon {
                Input::Rcon(line.to_owned())
            } else {
                Input::Console(line.to_owned())
            }
        });
        let said = self.run_console(line, rcon);
        if let Some(answer) = self.hold_for_plugin(answer, &said) {
            self.answer_console(answer, said);
        }
    }

    /// Applies the joins and leaves that the edge queued since the last tick.
    pub(crate) fn apply_presence(&mut self) {
        for uuid in std::mem::take(&mut self.places.unanswered) {
            self.abandon_login(uuid);
        }
        self.poll_lookups();
        for event in self.events.drain_presence() {
            match event {
                EdgeEvent::Joined {
                    profile,
                    connection,
                    saved,
                    commands,
                } => {
                    let uuid = profile.uuid;
                    self.join(profile, &connection, saved.map(|s| *s), commands);
                    self.turn_away(uuid);
                }
                EdgeEvent::Console { line, answer } => self.console_event(&line, answer),
                EdgeEvent::Said(said) => self.hear_cluster(said),
                EdgeEvent::Looked { ticket, found } => self.looked(ticket, found),
                EdgeEvent::Manage { call, answer } => {
                    self.note(|| Input::Management(call.clone()));
                    // The client that asked may have gone.
                    let _ = answer.send(self.manage(call));
                }
                EdgeEvent::Complete { line, answer } => {
                    // The console that asked may have gone.
                    let _ = answer.send(self.complete_console(&line));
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
                EdgeEvent::Database(reply) => {
                    self.note(|| Input::Database(reply.clone()));
                    self.host_reply(crate::kernel::DATABASE_SENDER, *reply);
                }
                EdgeEvent::Located(reply) => {
                    let sender = crate::kernel::STRUCTURES_SENDER;
                    self.job_reply(Input::Located, Job::Search, sender, reply);
                }
                EdgeEvent::Rendered(reply) => {
                    let sender = crate::kernel::IMAGES_SENDER;
                    self.job_reply(Input::Rendered, Job::Render, sender, reply);
                }
                EdgeEvent::Computed(reply) => {
                    let sender = crate::kernel::JOBS_SENDER;
                    self.job_reply(Input::Computed, Job::Compute, sender, reply);
                }
                EdgeEvent::Cluster(reply) => {
                    self.job_reply(Input::Cluster, Job::Cluster, CLUSTER_SENDER, reply);
                }
                EdgeEvent::Profiled(reply) => {
                    let sender = crate::kernel::PROFILES_SENDER;
                    self.job_reply(Input::Profiled, Job::Profile, sender, reply);
                }
                EdgeEvent::Fetched(reply) => {
                    let sender = crate::kernel::FETCH_SENDER;
                    self.job_reply(Input::Fetched, Job::Fetch, sender, reply);
                }
                EdgeEvent::Folder(change) => self.folder_changed(*change),
                EdgeEvent::Http(call) => self.http_request(*call),
                EdgeEvent::LoginAbandoned { uuid } => self.abandon_login(uuid),
                EdgeEvent::Left { uuid } => self.quit(uuid),
            }
        }
    }

    /// A player left: they are stowed, saved and removed.
    fn quit(&mut self, uuid: Uuid) {
        self.note(|| Input::Left { uuid });
        self.stow(uuid);
        self.count_leave(uuid);
        self.save_uuid(uuid);
        self.places.departed.push(uuid);
        if let Some(entity) = self.players.remove(&uuid) {
            self.worlds.set_online(uuid, false);
            self.notify_presence(entity, Notice::Left);
            self.remove_player(entity);
        }
    }

    /// A login ended before play: it gives up its own place and nothing else.
    fn abandon_login(&mut self, uuid: Uuid) {
        self.note(|| Input::LoginAbandoned { uuid });
        self.places.release(uuid);
    }

    fn join(
        &mut self,
        profile: PlayerProfile,
        connection: &ConnectionInfo,
        saved: Option<SavedPlayer>,
        commands: tokio::sync::mpsc::Sender<PlayerCommand>,
    ) {
        // The old connection of the same player is saved before it is read.
        self.stow(profile.uuid);
        self.count_leave(profile.uuid);
        self.save_uuid(profile.uuid);
        let saved = saved.or_else(|| self.load_player(profile.uuid));
        self.note(|| Input::Joined {
            profile: profile.clone(),
            connection: connection.clone(),
            saved: saved.clone().map(Box::new),
        });
        self.remember_name(&profile);
        // The edge ends the old connection first; this is a late leave.
        if let Some(old) = self.players.remove(&profile.uuid) {
            self.notify_presence(old, Notice::Left);
            self.remove_player(old);
        }
        let entity = self.store.spawn();
        let _ = self.store.set(entity, PROFILE, &profile_row(&profile));
        let row = connection_row(connection, self.tick);
        let _ = self.store.set(entity, CONNECTION, &row);
        let _ = self.handles.ensure(entity);
        self.players.insert(profile.uuid, entity);
        self.worlds.set_online(profile.uuid, true);
        self.clients.insert(entity, commands);
        // Before every other command: see `join_last_death`.
        let died = saved.as_ref().and_then(|s| s.last_death.as_deref());
        self.join_last_death(entity, died);
        self.places.release(profile.uuid);
        self.enter_default(entity);
        self.worlds.set_client(entity, |r| {
            r.info = connection.client.clone();
            r.operator = connection.operator;
        });
        self.place_at_spawn(entity);
        self.addresses.insert(entity, connection.remote_ip);
        if let Some(saved) = &saved {
            self.restore_player(entity, saved);
        }
        self.join_game_mode(entity, saved.is_some());
        if saved.is_none() {
            self.spread_joined(entity);
        }
        // A proxy's login packet has the distance that its game instance started with.
        if self.play.distance_changed {
            let distance = self.cfg.simulation_distance;
            self.send_command(entity, PlayerCommand::SimulationDistance(distance));
        }
        self.join_inventory(entity, saved.as_ref());
        self.join_hunger(entity, saved.as_ref().map(|s| s.food));
        self.show_difficulty(entity);
        self.join_exposure(entity, saved.as_ref().map(|s| s.exposure));
        self.join_statistics(entity, profile.uuid, saved.as_ref());
        self.join_advancements(entity, profile.uuid);
        self.send_tree(entity);
        self.join_links(entity);
        self.notify_presence(entity, Notice::Joined);
        if saved.is_some_and(|s| s.health <= 0.0) {
            self.respawn_joined(entity);
        }
        let player = self.handles.ensure(entity);
        self.pending_joins
            .push(crate::kernel::events::wire::JoinInfo { player, profile });
    }

    /// Drops everything that is kept for a player's entity.
    fn remove_player(&mut self, entity: EntityId) {
        self.leave(entity);
        self.clients.remove(&entity);
        self.handles.release(entity);
        self.parts.forget(entity);
        self.actions.forget(entity);
        self.addresses.remove(&entity);
        self.blocks.forget(entity);
        self.melee.forget(entity);
        self.projectiles.forget(entity);
        self.inventories.players.remove(&entity);
        self.bodies.remove(&entity);
        self.cameras.remove(&entity);
        self.statistics.remove(&entity);
        self.advancements.remove(&entity);
        self.forget_waypoints(entity);
        self.offered.forget(entity);
        self.fakes.forget(entity);
        self.entities.tags.forget(entity);
        self.store.despawn(entity);
    }
}
