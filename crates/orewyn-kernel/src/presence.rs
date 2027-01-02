//! Players are entities while they are connected.

pub(crate) mod away;
mod change;
mod join;
pub(crate) mod roster;

use crate::kernel::events::chain::New;
use crate::kernel::events::state::Reply;
use crate::kernel::events::wire::Body;
use crate::kernel::saving::Asker;
use crate::kernel::tick::SWITCH;
use crate::model::{EdgeEvent, Input, ManagementCall, ManagementReply, Notice};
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
            crate::kernel::component_defs::define(&mut self.store, name, size, None);
        }
        let manifests = self.slots.iter().map(|s| &s.manifest);
        for m in manifests {
            crate::kernel::component_defs::define_all(&mut self.store, m);
        }
    }

    /// Runs a call of the management protocol.
    fn manage_event(&mut self, call: ManagementCall, answer: oneshot::Sender<ManagementReply>) {
        self.note(|| Input::Management(call.clone()));
        if call == ManagementCall::Save {
            // Answered when everything is written.
            self.ask_save(Asker::Management(answer));
        } else {
            // The client that asked may have gone.
            let _ = answer.send(self.manage(call));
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
        let answer = self.hold_for_later(answer);
        if let Some(answer) = self.hold_for_plugin(answer, &said) {
            self.answer_console(answer, said);
        }
    }

    /// What a tick does for presence before it takes the queued events.
    pub(crate) fn settle_presence(&mut self) {
        for uuid in std::mem::take(&mut self.places.unanswered) {
            self.abandon_login(uuid);
        }
        self.poll_lookups();
    }

    /// Holds a proxy's move of a player until the plugins decide.
    fn switching(
        &mut self,
        request: crate::model::SwitchRequest,
        answer: oneshot::Sender<crate::model::Transition>,
    ) {
        self.note(|| Input::Switching(request.clone()));
        self.deferred.push(New {
            event: SWITCH.into(),
            world: crate::kernel::events::WorldName::default(),
            body: Body::Switch(request),
            reply: Some(Reply::Switch(answer)),
        });
    }

    /// Applies one event of the presence queue.
    pub(crate) fn take_event(&mut self, event: EdgeEvent) {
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
            EdgeEvent::Placed { ticket } => self.placing_step(ticket),
            EdgeEvent::Manage { call, answer } => self.manage_event(call, answer),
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
            EdgeEvent::Nearest(reply) => {
                let sender = crate::kernel::NEAREST_SENDER;
                self.job_reply(Input::Nearest, Job::Search, sender, reply);
            }
            EdgeEvent::Biomes(reply) => {
                let sender = crate::kernel::replies::BIOMES_SENDER;
                self.job_reply(Input::Biomes, Job::Search, sender, reply);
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
            EdgeEvent::AwayData(reply) => self.away_answered(reply),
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
            EdgeEvent::Switching { request, answer } => self.switching(request, answer),
            EdgeEvent::LoginAbandoned { uuid } => self.abandon_login(uuid),
            EdgeEvent::Left { uuid } => self.quit(uuid),
        }
    }

    /// A player left: they are stowed, saved and removed.
    fn quit(&mut self, uuid: Uuid) {
        self.note(|| Input::Left { uuid });
        self.stow(uuid);
        self.say_goodbye(uuid);
        self.save_leaving(uuid);
        self.places.departed.push(uuid);
        if let Some(entity) = self.players.remove(&uuid) {
            self.relist_players();
            self.worlds.set_online(uuid, false);
            self.notify_presence(entity, Notice::Left);
            self.remove_player(entity);
            self.tracking.disguises.forget(uuid);
        }
    }

    /// A login ended before play: it gives up its own place and nothing else.
    fn abandon_login(&mut self, uuid: Uuid) {
        self.note(|| Input::LoginAbandoned { uuid });
        self.places.release(uuid);
        self.forget_expected(uuid);
    }

    /// Drops everything that is kept for a player's entity.
    fn remove_player(&mut self, entity: EntityId) {
        // While its account name can still be read.
        self.forget_profile(entity);
        self.leave(entity);
        self.clients.remove(&entity);
        self.play.behind.remove(&entity);
        self.handles.release(entity);
        self.activity.forget(entity);
        self.actions.forget(entity);
        self.spec_tables.forget(entity);
        self.addresses.remove(&entity);
        self.blocks.forget(entity);
        self.end_block_hold(entity);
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
