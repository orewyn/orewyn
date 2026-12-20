//! One tick: drain the edge queues, raise the events, run them through the
//! pipeline, call each plugin that has queries or messages, answer the edge.

pub mod pool;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use loam_contracts::Registry;
use loam_model::{EdgeEvents, PlayerCommand};
use loam_plugin::{Band, PluginId, Resolved};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::events::chain::{Chain, New};
use crate::events::inspector::Inspector;
use crate::events::state::Reply;
use crate::events::wire::{Body, JoinInfo, LoginInfo};
use crate::events::{Catalog, Origin};
use crate::handles::SharedHandles;
use crate::kernel::KernelConfig;
use crate::pipeline::Kernel;
use crate::plugin::{BusMessage, PluginFault, WorldEvent};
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
    /// The partition: the world of each player entity.
    pub members: BTreeMap<EntityId, String>,
    pub world_plugins: Vec<WorldPlugin>,
    pub pending_events: Vec<WorldEvent>,
    pub pending_joins: Vec<JoinInfo>,
    pub inboxes: BTreeMap<(String, String), Vec<BusMessage>>,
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
        self.tick += 1;
        self.stats.set_tick(self.tick);
        self.apply_presence();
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
                body: e.core.body,
                reply: None,
            })
            .collect();
        self.run_systems();
        self.settle_traps();
        self.apply_requests();
        self.close_tap();
    }

    /// Everything raised since the last tick, in raise order: what the last
    /// tick deferred, world events, joins, logins, then server list requests.
    fn raise_all(&mut self) -> Vec<New> {
        let mut first = std::mem::take(&mut self.deferred);
        for w in std::mem::take(&mut self.pending_events) {
            first.push(New {
                event: w.event.to_owned(),
                world: w.world.clone(),
                body: Body::World(w),
                reply: None,
            });
        }
        for j in std::mem::take(&mut self.pending_joins) {
            let world = self
                .players
                .get(&j.profile.uuid)
                .and_then(|e| self.members.get(e))
                .cloned()
                .unwrap_or_default();
            first.push(New {
                event: JOIN.to_owned(),
                world,
                body: Body::Join(j),
                reply: None,
            });
        }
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
                body: Body::Login(info),
                reply: Some(Reply::Login(l.reply)),
            });
        }
        for p in self.events.drain_status(self.cfg.status_batch) {
            self.note(|| loam_model::Input::Status(p.request.clone()));
            first.push(New {
                event: PING.to_owned(),
                world: String::new(),
                body: Body::Ping(p.request),
                reply: Some(Reply::Ping(p.reply)),
            });
        }
        first
    }

    /// Calls each plugin that has queries or bus messages, once.
    fn run_systems(&mut self) {
        for i in 0..self.slots.len() {
            let Some(slot) = self.slots.get(i) else {
                continue;
            };
            if !slot.on {
                continue;
            }
            let messages = slot
                .world
                .clone()
                .and_then(|w| self.inboxes.remove(&(slot.manifest.id.to_string(), w)))
                .unwrap_or_default();
            if slot.manifest.queries.is_empty() && messages.is_empty() {
                continue;
            }
            match self.call_with(i, |input| input.messages = messages) {
                Ok(out) => {
                    let raised = self.accept(i, out);
                    if !raised.is_empty() {
                        self.defer_raised(i, raised);
                    }
                }
                Err(PluginFault::Trap(_) | PluginFault::Failed(_)) => {}
            }
        }
    }

    /// Events that a system call raised run in the next tick.
    fn defer_raised(&mut self, i: usize, raised: Vec<crate::events::chain::Raise>) {
        let world = self
            .slots
            .get(i)
            .and_then(|s| s.world.clone())
            .unwrap_or_default();
        for r in raised {
            if self.catalog.definer(&r.event).is_some() {
                self.deferred.push(New {
                    event: r.event,
                    world: world.clone(),
                    body: Body::Custom(r.payload),
                    reply: None,
                });
            }
        }
    }
}
