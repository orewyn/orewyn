//! Players are entities while they are connected.

mod change;
mod join;

use crate::model::{EdgeEvent, Input, Notice};
use tokio::sync::oneshot;
use uuid::Uuid;

use crate::kernel::CLUSTER_SENDER;
use crate::kernel::players::{
    CONNECTION, CONNECTION_SIZE, POSITION, POSITION_SIZE, PROFILE, PROFILE_SIZE,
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
