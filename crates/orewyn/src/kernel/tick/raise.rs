//! The events that a tick starts with.

use super::{JOIN, LOGIN, LOOT_LOAD, PING, RECIPE_LOAD, State};

/// The event that asks plugins to add their advancements.
const ADVANCEMENT_LOAD: &str = "orewyn:advancement/load";
use crate::kernel::events::chain::New;
use crate::kernel::events::state::Reply;
use crate::kernel::events::wire::{Body, LoginInfo};

impl State {
    /// What was held back for the plugins, and what clients and the console did.
    /// Exertion and console commands are of a whole tick: only its start takes them.
    fn held_events(&mut self, whole_tick: bool) -> Vec<New> {
        [
            self.block_events(),
            self.portal_events(),
            self.lightning_events(),
            self.rest_events(),
            self.life_events(),
            self.change_events(),
            self.damage_events(),
            self.mob_death_events(),
            self.effect_events(),
            self.action_events(),
            if whole_tick {
                self.exertion_events()
            } else {
                Vec::new()
            },
            self.build_events(),
            self.item_events(),
            self.act_events(),
            self.entity_act_events(),
            self.item_flow_events(),
            if whole_tick {
                self.console_events()
            } else {
                Vec::new()
            },
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// What can be posted as soon as it is raised.
    pub(super) fn raised_events(&mut self) -> Vec<New> {
        let mut events = self.reward_events();
        events.extend(self.progress_events());
        events.extend(self.world_events());
        events.extend(self.held_events(false));
        events
    }

    /// What happened in the worlds, each with its region.
    fn world_events(&mut self) -> Vec<New> {
        let mut events = Vec::new();
        for mut w in std::mem::take(&mut self.pending_events) {
            // A player that left has its region from the raise; one that
            // entered gets the region that this tick's map gave it.
            if w.region.is_none() {
                w.region = match (&w.entity, w.chunk) {
                    (Some(e), _) => self.region_at_point(&w.world, e.position),
                    (None, Some([x, z])) => {
                        let middle = |c: i32| f64::from(c) * 16.0 + 8.0;
                        self.region_at_point(&w.world, [middle(x), 0.0, middle(z)])
                    }
                    (None, None) => self.region_of_handle(w.player),
                };
            }
            events.push(New {
                event: w.event.to_owned(),
                world: w.world.clone(),
                region: w.region,
                body: Body::World(w),
                reply: None,
            });
        }
        events
    }

    /// Everything raised since the last tick, in raise order: what the last
    /// tick deferred, world events, joins, logins, then server list requests.
    pub(super) fn raise_all(&mut self) -> Vec<New> {
        let mut first = std::mem::take(&mut self.deferred);
        if std::mem::take(&mut self.data_load) {
            first.extend([LOOT_LOAD, RECIPE_LOAD, ADVANCEMENT_LOAD].map(|event| New {
                event: event.to_owned(),
                world: String::new(),
                region: None,
                body: Body::Custom(Vec::new()),
                reply: None,
            }));
        }
        first.extend(self.reward_events());
        first.extend(self.progress_events());
        first.extend(self.world_events());
        for j in std::mem::take(&mut self.pending_joins) {
            let entity = self.players.get(&j.profile.uuid).copied();
            let world = entity
                .and_then(|e| self.members.get(&e))
                .cloned()
                .unwrap_or_default();
            let region = entity
                .and_then(|e| self.parts.region_of(e))
                .map(|(_, k)| *k);
            first.push(New {
                event: JOIN.to_owned(),
                world,
                region,
                body: Body::Join(j),
                reply: None,
            });
        }
        first.extend(self.held_events(true));
        let online = u32::try_from(self.taken_places()).unwrap_or(u32::MAX);
        for l in self.events.drain_login(self.cfg.status_batch) {
            self.note(|| crate::model::Input::Login(l.request.clone()));
            self.notify(crate::model::Notice::LoginAttempt);
            let info = LoginInfo {
                profile: l.request.profile,
                connection: l.request.connection,
                online,
                max: self.max_players(),
                cookies: l.request.cookies,
            };
            first.push(New {
                event: LOGIN.to_owned(),
                world: String::new(),
                region: None,
                body: Body::Login(info),
                reply: Some(Reply::Login(l.reply)),
            });
        }
        for p in self.events.drain_status(self.cfg.status_batch) {
            self.note(|| crate::model::Input::Status(p.request.clone()));
            first.push(New {
                event: PING.to_owned(),
                world: String::new(),
                region: None,
                body: Body::Ping(p.request),
                reply: Some(Reply::Ping(p.reply)),
            });
        }
        first
    }
}
