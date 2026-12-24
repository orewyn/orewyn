//! One tick: drain the edge queues, raise the events, run them through the
//! pipeline, call each plugin that has queries or messages, answer the edge.

mod gauges;
mod phases;
pub mod pool;
mod raise;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_contracts::Registry;
use orewyn_model::{EdgeEvents, PlayerCommand};
use orewyn_plugin::{Band, PluginId, Resolved};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::config::KernelConfig;
use crate::events::chain::{Chain, New};
use crate::events::inspector::Inspector;
use crate::events::wire::JoinInfo;
use crate::events::{Catalog, Origin};
use crate::handles::SharedHandles;
use crate::pipeline::Kernel;
use crate::plugin::{BusMessage, WorldEvent};
use crate::slot::PluginSlot;
use crate::stats::KernelStats;
use crate::store::{EntityId, Store};
use crate::world_plugin::WorldPlugin;
use crate::worlds::Worlds;

/// The status ping event.
pub const PING: &str = "orewyn:status/ping";
/// The login event.
pub const LOGIN: &str = "orewyn:player/login";
/// The join event.
pub const JOIN: &str = "orewyn:player/join";
/// The event that asks plugins for their loot table edits.
pub const LOOT_LOAD: &str = "orewyn:loot/load";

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
    /// What temporary worlds are made from.
    pub templates: crate::chunks::TemplateWorlds,
    /// What each client has been told about, by player.
    pub streams: BTreeMap<EntityId, crate::chunks::Stream>,
    pub portals: crate::portals::Portals,
    /// Reload sets that wait for the next tick boundary.
    pub reload: Option<crate::reload::ReloadReceiver>,
    /// The last state of plugin copies that a reload removed, by plugin, world and region.
    pub parked: BTreeMap<(PluginId, String, u64), (String, Vec<crate::reload::StateEntry>)>,
    pub pending_events: Vec<WorldEvent>,
    /// Whether the next tick raises `orewyn:loot/load`.
    pub loot_load: bool,
    pub pending_joins: Vec<JoinInfo>,
    /// The rules of players, from the config.
    pub player_settings: crate::PlayerSettings,
    /// The moves of each player in this tick.
    pub moves: crate::movement::Moves,
    /// The pose of each player.
    pub bodies: BTreeMap<EntityId, crate::tracking::Body>,
    /// What each client knows about the other players.
    pub tracking: crate::tracking::Tracking,
    /// The other entities.
    pub entities: crate::entities::Entities,
    /// The NPCs that plugins spawned.
    pub npcs: crate::npcs::Npcs,
    /// What clients did since the last tick, and who is being set back.
    pub actions: crate::actions::Actions,
    /// What players hold and dig, and the blocks that changed in this tick.
    pub blocks: crate::blocks::Blocks,
    /// What players carry, their open screens and the furnaces that burn.
    pub inventories: crate::inventory::Inventories,
    /// Bus messages by plugin, world and region (0 below region scope).
    pub inboxes: BTreeMap<(String, String, u64), Vec<BusMessage>>,
    pub trap_totals: BTreeMap<PluginId, u32>,
    pub tick: u64,
    pub cfg: KernelConfig,
    pub stats: Arc<KernelStats>,
    pub catalog: Arc<Catalog>,
    pub inspector: Arc<Inspector>,
    pub next_event: u64,
    /// Events that passed the generation limit, for the next tick.
    pub deferred: Vec<New>,
    /// Players whose login passed and who have not joined yet.
    pub reserved: BTreeSet<Uuid>,
    pub rank: BTreeMap<PluginId, u32>,
    pub bands: BTreeMap<PluginId, Band>,
    pub max_child_depth: u32,
    /// The settings of the commands and what they act on.
    pub commands: crate::CommandEnv,
    /// The address each player connected from.
    pub addresses: BTreeMap<EntityId, std::net::IpAddr>,
    /// The commands that plugins add, as of the last load.
    pub plugin_commands: Vec<orewyn_model::command::CommandSpec>,
    /// What the console command that runs now has said.
    pub console_answer: Option<String>,
    /// The search of `/locate` that runs.
    pub locating: Option<crate::commands::Locating>,
    /// The day cycle of each world.
    pub clocks: crate::clock::Clocks,
    /// The game rules of each world.
    pub rules: crate::rules::WorldRules,
    /// The world border of each world.
    pub borders: crate::border::Borders,
    /// Failing saves and the free space.
    pub health: crate::save_health::SaveHealth,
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
            let catalog = Arc::clone(&self.catalog);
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
            .map(|e| {
                let core = e.into_core();
                New {
                    event: core.event,
                    world: core.world,
                    region: core.region,
                    body: core.body,
                    reply: None,
                }
            })
            .collect();
        self.tick_clocks();
        self.tick_borders();
        self.poll_locate();
        let changed = self.tick_chunks();
        for (world, report) in &changed {
            self.wake_loaded(world, &report.ready);
        }
        self.stream_chunks(&changed);
        self.tick_portals();
        self.tick_blocks();
        self.tick_furnaces();
        self.run_systems();
        self.settle_traps();
        self.apply_requests();
        self.flush_blocks();
        self.track_entities();
        self.autosave_players();
        self.periodic_saves();
        self.watch_saves();
        self.close_tap();
        self.mark_tick();
        self.publish_gauges();
    }
}
