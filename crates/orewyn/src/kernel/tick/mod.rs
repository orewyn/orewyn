//! One tick: drain the edge queues, raise the events, run them through the
//! pipeline, call each plugin that has queries or messages, answer the edge.

mod gauges;
mod phases;
pub mod pool;
mod raise;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::model::{EdgeEvents, PlayerCommand};
use crate::plugin::contracts::Registry;
use crate::plugin::{Band, PluginId, Resolved};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::kernel::config::KernelConfig;
use crate::kernel::events::chain::{Chain, New};
use crate::kernel::events::inspector::Inspector;
use crate::kernel::events::wire::JoinInfo;
use crate::kernel::events::{Catalog, Origin};
use crate::kernel::handles::SharedHandles;
use crate::kernel::pipeline::Kernel;
use crate::kernel::plugin::{BusMessage, WorldEvent};
use crate::kernel::slot::PluginSlot;
use crate::kernel::stats::KernelStats;
use crate::kernel::store::{EntityId, Store};
use crate::kernel::world_plugin::WorldPlugin;
use crate::kernel::worlds::Worlds;

/// The status ping event.
pub const PING: &str = "orewyn:status/ping";
/// The login event.
pub const LOGIN: &str = "orewyn:player/login";
/// The join event.
pub const JOIN: &str = "orewyn:player/join";
/// The event that asks plugins for their loot table edits.
pub const LOOT_LOAD: &str = "orewyn:loot/load";
/// Raised when the recipes are ready for edits.
pub const RECIPE_LOAD: &str = "orewyn:recipe/load";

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
    pub parts: crate::kernel::partition::Partitions,
    /// The partition: the world of each player entity.
    pub members: BTreeMap<EntityId, String>,
    pub world_plugins: Vec<WorldPlugin>,
    /// The chunks of the worlds that load them.
    pub chunks: BTreeMap<String, crate::kernel::chunks::WorldChunks>,
    /// What temporary worlds are made from.
    pub templates: crate::kernel::chunks::TemplateWorlds,
    /// What each client has been told about, by player.
    pub streams: BTreeMap<EntityId, crate::kernel::chunks::Stream>,
    pub portals: crate::kernel::portals::Portals,
    /// Reload sets that wait for the next tick boundary.
    pub reload: Option<crate::kernel::reload::ReloadReceiver>,
    /// The last state of plugin copies that a reload removed, by plugin, world and region.
    pub parked: BTreeMap<(PluginId, String, u64), (String, Vec<crate::kernel::reload::StateEntry>)>,
    pub pending_events: Vec<WorldEvent>,
    /// Whether the next tick asks plugins for their loot, recipe and advancement edits.
    pub data_load: bool,
    pub pending_joins: Vec<JoinInfo>,
    /// The rules of players, from the config.
    pub player_settings: crate::kernel::PlayerSettings,
    /// The moves of each player in this tick.
    pub moves: crate::kernel::movement::Moves,
    /// What each player has done, counted.
    pub statistics: BTreeMap<EntityId, crate::model::statistics::Statistics>,
    /// The advancements of each player.
    pub advancements: BTreeMap<EntityId, crate::kernel::advancements::Watched>,
    /// The pose of each player.
    pub bodies: BTreeMap<EntityId, crate::kernel::tracking::Body>,
    /// What each client knows about the other players.
    pub tracking: crate::kernel::tracking::Tracking,
    /// The spectators that view through an entity.
    pub cameras: crate::kernel::spectate::Cameras,
    /// The other entities.
    pub entities: crate::kernel::entities::Entities,
    /// The NPCs that plugins spawned.
    pub npcs: crate::kernel::npcs::Npcs,
    pub links: crate::kernel::links::PluginLinks,
    /// What clients did since the last tick, and who is being set back.
    pub actions: crate::kernel::actions::Actions,
    /// What players hold and dig, and the blocks that changed in this tick.
    pub blocks: crate::kernel::blocks::Blocks,
    /// Who fights whom: health, cooldowns and the hits that wait.
    pub melee: crate::kernel::melee::Melee,
    pub deaths: crate::kernel::death::Deaths,
    pub rest: crate::kernel::rest::Rest,
    pub projectiles: crate::kernel::projectiles::Projectiles,
    /// What players carry, their open screens and the furnaces that burn.
    pub inventories: crate::kernel::inventory::Inventories,
    /// Bus messages by plugin, world and region (0 below region scope).
    pub inboxes: BTreeMap<(String, String, u64), Vec<BusMessage>>,
    /// The path searches of `host:paths`.
    pub paths: crate::kernel::paths::Paths,
    pub trap_totals: BTreeMap<PluginId, u32>,
    pub tick: u64,
    pub cfg: KernelConfig,
    pub stats: Arc<KernelStats>,
    pub catalog: Arc<Catalog>,
    pub inspector: Arc<Inspector>,
    pub next_event: u64,
    /// Events that passed the generation limit, for the next tick.
    pub deferred: Vec<New>,
    /// The places of logins that have not reached play.
    pub places: crate::kernel::places::Places,
    pub rank: BTreeMap<PluginId, u32>,
    pub bands: BTreeMap<PluginId, Band>,
    pub max_child_depth: u32,
    /// The settings of the commands and what they act on.
    pub commands: crate::kernel::CommandEnv,
    /// The address each player connected from.
    pub addresses: BTreeMap<EntityId, std::net::IpAddr>,
    /// The commands that plugins add, as of the last load.
    pub plugin_commands: Vec<crate::model::command::CommandSpec>,
    /// The plugin commands of the console and RCON that are not answered yet.
    pub consoles: crate::kernel::commands::Consoles,
    /// The commands that wait for who a name belongs to.
    pub lookups: crate::kernel::commands::Lookups,
    /// The search of `/locate` that runs.
    pub locating: Option<crate::kernel::commands::Locating>,
    /// The day cycle of each world.
    pub clocks: crate::kernel::clock::Clocks,
    /// The game rules of each world.
    pub rules: crate::kernel::rules::WorldRules,
    /// The world border of each world.
    pub borders: crate::kernel::border::Borders,
    /// The runs of `pregenerate`.
    pub pregeneration: crate::kernel::pregen::Pregeneration,
    /// Failing saves and the free space.
    pub health: crate::kernel::save_health::SaveHealth,
    /// Collects the record of each tick, when recording or replaying.
    pub tap: Option<crate::kernel::replay::Tap>,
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
        self.worlds.set_timer_tick(self.tick);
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
        self.tick_tickets();
        let autosave = self.begin_autosave();
        let changed = self.tick_chunks_and_runs(autosave);
        for (world, report) in &changed {
            self.wake_loaded(world, &report.ready);
        }
        self.follow_cameras();
        self.stream_chunks(&changed);
        self.tick_portals();
        self.push_carts();
        self.find_touching();
        self.shut_lost_lids();
        self.tick_blocks();
        self.tick_dispensers();
        self.tick_block_entities();
        self.tick_spawning();
        self.tick_living();
        self.tick_drops();
        self.tick_projectiles();
        self.tick_hoppers();
        self.count_time();
        self.tick_contacts();
        self.tick_environment();
        self.tick_status_effects();
        self.tick_hunger();
        self.tick_rest();
        self.tick_advancements();
        self.run_systems();
        self.settle_traps();
        self.apply_requests();
        // After the plugins of this tick, so a reload never leaves a tick without their recipes.
        self.apply_recipe_edits();
        self.publish_entities();
        self.flush_blocks();
        self.tick_paths();
        self.tick_sensors();
        self.track_entities();
        self.autosave_players();
        self.end_autosave(autosave);
        self.periodic_saves();
        self.watch_saves();
        self.close_tap();
        self.mark_tick();
        self.publish_gauges();
    }
}
