//! One tick: drain the edge queues, raise the events, run them through the
//! pipeline, call each plugin that has queries or messages, answer the edge.

mod phases;
pub mod pool;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use loam_contracts::Registry;
use loam_model::{EdgeEvents, PlayerCommand};
use loam_plugin::{Band, PluginId, Resolved};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::config::KernelConfig;
use crate::events::chain::{Chain, New};
use crate::events::inspector::Inspector;
use crate::events::state::Reply;
use crate::events::wire::{Body, JoinInfo, LoginInfo};
use crate::events::{Catalog, Origin};
use crate::handles::SharedHandles;
use crate::pipeline::Kernel;
use crate::pipeline::jobs::Job;
use crate::plugin::{BusMessage, WorldEvent};
use crate::slot::PluginSlot;
use crate::stats::KernelStats;
use crate::store::{EntityId, Store};
use crate::world_plugin::WorldPlugin;
use crate::worlds::Worlds;

/// The status ping event.
pub const PING: &str = "loam:status/ping";
/// The login event.
pub const LOGIN: &str = "loam:player/login";
/// The join event.
pub const JOIN: &str = "loam:player/join";

/// Everything the tick loop owns.
pub(crate) struct State {
    pub store: Store,
    pub handles: SharedHandles,
    pub events: EdgeEvents,
    pub slots: Vec<PluginSlot>,
    pub graph: Resolved,
    pub registry: Arc<Registry>,
    pub players: BTreeMap<Uuid, EntityId>,
    pub clients: BTreeMap<EntityId, mpsc::Sender<PlayerCommand>>,
    pub worlds: Arc<Worlds>,
    /// The pool that runs the lanes of a phase.
    pub pool: pool::Pool,
    /// What a lane costs, which decides whether the pool is worth waking.
    pub pace: pool::Pace,
    /// The group of each plugin that can reach others through contracts.
    pub components: BTreeMap<PluginId, usize>,
    /// Regions that merged away, by world and key, and the region that took them.
    pub absorbed: BTreeMap<(String, u64), u64>,
    /// Region maps, positions and the partitions that follow.
    pub parts: crate::partition::Partitions,
    /// The partition: the world of each player entity.
    pub members: BTreeMap<EntityId, String>,
    pub world_plugins: Vec<WorldPlugin>,
    /// The chunks of the worlds that load them.
    pub chunks: BTreeMap<String, crate::chunks::WorldChunks>,
    /// What each client has been told about, by player.
    pub streams: BTreeMap<EntityId, crate::chunks::Stream>,
    /// Reload sets that wait for the next tick boundary.
    pub reload: Option<crate::reload::ReloadReceiver>,
    /// The last state of plugin copies that a reload removed, by plugin, world and region.
    pub parked: BTreeMap<(PluginId, String, u64), (String, Vec<crate::reload::StateEntry>)>,
    pub pending_events: Vec<WorldEvent>,
    pub pending_joins: Vec<JoinInfo>,
    /// What clients did since the last tick, and who is being set back.
    pub actions: crate::actions::Actions,
    /// Bus messages by plugin, world and region (0 below region scope).
    pub inboxes: BTreeMap<(String, String, u64), Vec<BusMessage>>,
    pub trap_totals: BTreeMap<PluginId, u32>,
    pub tick: u64,
    pub cfg: KernelConfig,
    pub stats: Arc<KernelStats>,
    pub catalog: Catalog,
    pub inspector: Arc<Inspector>,
    pub next_event: u64,
    /// Events that passed the generation limit, for the next tick.
    pub deferred: Vec<New>,
    /// Players whose login passed and who have not joined yet.
    pub reserved: BTreeSet<Uuid>,
    pub rank: BTreeMap<PluginId, u32>,
    pub bands: BTreeMap<PluginId, Band>,
    pub max_child_depth: u32,
    /// Collects the record of each tick, when recording or replaying.
    pub tap: Option<crate::replay::Tap>,
}

impl State {
    /// Who decides for a slot: its plugin, its band after the config, its rank.
    pub(crate) fn origin(&self, slot: &PluginSlot) -> Origin {
        let id = slot.id();
        Origin {
            band: self.bands.get(id).copied().unwrap_or(slot.manifest.band),
            rank: self.rank.get(id).copied().unwrap_or(u32::MAX),
            plugin: id.clone(),
        }
    }

    pub(crate) fn run_tick(&mut self) {
        self.apply_waiting_reload();
        self.tick += 1;
        self.stats.set_tick(self.tick);
        self.prepare();
        let first = self.raise_all();
        let insp = Arc::clone(&self.inspector);
        let (tick, max_depth, mut next_id) = (self.tick, self.max_child_depth, self.next_event);
        let left = {
            let catalog = self.catalog.clone();
            let mut driver = Kernel { st: self, catalog };
            let mut chain = Chain {
                driver: &mut driver,
                insp: &insp,
                next_id: &mut next_id,
                tick,
                max_depth,
            };
            chain.run(first)
        };
        self.next_event = next_id;
        self.deferred = left
            .into_iter()
            .map(|e| New {
                event: e.core.event,
                world: e.core.world,
                region: e.core.region,
                body: e.core.body,
                reply: None,
            })
            .collect();
        let changed = self.tick_chunks();
        self.stream_chunks(&changed);
        self.run_systems();
        self.settle_traps();
        self.apply_requests();
        self.periodic_saves();
        self.stats.set_players(self.players.len());
        self.close_tap();
        self.mark_tick();
    }

    /// Everything raised since the last tick, in raise order: what the last
    /// tick deferred, world events, joins, logins, then server list requests.
    fn raise_all(&mut self) -> Vec<New> {
        let mut first = std::mem::take(&mut self.deferred);
        for mut w in std::mem::take(&mut self.pending_events) {
            // A player that left has its region from the raise; one that
            // entered gets the region that this tick's map gave it.
            if w.region.is_none() {
                w.region = self.region_of_handle(w.player);
            }
            first.push(New {
                event: w.event.to_owned(),
                world: w.world.clone(),
                region: w.region,
                body: Body::World(w),
                reply: None,
            });
        }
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
        first.extend(self.action_events());
        let online = u32::try_from(self.players.len() + self.reserved.len()).unwrap_or(u32::MAX);
        for l in self.events.drain_login(self.cfg.status_batch) {
            self.note(|| loam_model::Input::Login(l.request.clone()));
            let info = LoginInfo {
                profile: l.request.profile,
                connection: l.request.connection,
                online,
                max: self.cfg.max_players,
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
            self.note(|| loam_model::Input::Status(p.request.clone()));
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

    /// Calls each plugin copy that has queries or bus messages, once.
    fn run_systems(&mut self) {
        let mut jobs = Vec::new();
        for i in 0..self.slots.len() {
            let Some(slot) = self.slots.get(i) else {
                continue;
            };
            if !slot.on {
                continue;
            }
            let key = (
                slot.manifest.id.to_string(),
                slot.world.clone().unwrap_or_default(),
                slot.region.map_or(0, |r| r.0),
            );
            let has_queries = !slot.manifest.queries.is_empty();
            let messages = if slot.world.is_some() {
                self.inboxes.remove(&key).unwrap_or_default()
            } else {
                Vec::new()
            };
            if !has_queries && messages.is_empty() {
                continue;
            }
            jobs.push(Job {
                slot: i,
                fill: Box::new(move |input| input.messages = messages),
            });
        }
        for (i, result) in self.run_jobs(jobs) {
            if let Ok(out) = result {
                let raised = self.accept(i, out);
                if !raised.is_empty() {
                    self.defer_raised(i, raised);
                }
            }
        }
    }
}
