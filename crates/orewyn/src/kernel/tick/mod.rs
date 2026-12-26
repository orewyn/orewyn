//! One tick: drain the edge queues, raise the events, run them through the
//! pipeline, call each plugin that has queries or messages, answer the edge.

mod beside;
mod gauges;
mod names;
mod phases;
pub mod pool;
mod raise;
mod region_log;
mod stances;
mod world;

pub use names::{JOIN, LOGIN, LOOT_LOAD, PING, RECIPE_LOAD};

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

/// Everything the tick loop owns.
pub(crate) struct State {
    pub store: Store,
    pub handles: SharedHandles,
    pub events: EdgeEvents,
    pub slots: Vec<PluginSlot>,
    /// The blocks that plugins claim.
    pub claims: crate::kernel::claims::Claims,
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
    pub statistics: BTreeMap<EntityId, crate::kernel::Shared<crate::model::statistics::Statistics>>,
    /// The advancements of each player.
    pub advancements: BTreeMap<EntityId, crate::kernel::advancements::Watched>,
    /// What plugins are told of statistics and advancements.
    pub news: crate::kernel::plugin_progress::News,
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
    /// The pause links and resource packs of plugins.
    pub offered: crate::kernel::packs::Offered,
    /// The fake blocks that plugins show players.
    pub fakes: crate::kernel::fakes::Fakes,
    /// What clients did since the last tick, and who is being set back.
    pub actions: crate::kernel::actions::Actions,
    pub(crate) acts: crate::kernel::acts::Acts,
    /// What players hold and dig, and the blocks that changed in this tick.
    pub blocks: crate::kernel::blocks::Blocks,
    /// Who fights whom: health, cooldowns and the hits that wait.
    pub melee: crate::kernel::melee::Melee,
    pub deaths: crate::kernel::death::Deaths,
    pub rest: crate::kernel::rest::Rest,
    /// The changes of players that wait for their events.
    pub changes: crate::kernel::changes::Changes,
    pub projectiles: crate::kernel::projectiles::Projectiles,
    /// What players carry, their open screens and the furnaces that burn.
    pub inventories: crate::kernel::inventory::Inventories,
    /// Bus messages by plugin, world and region (0 below region scope).
    pub inboxes: BTreeMap<(String, String, u64), Vec<BusMessage>>,
    /// The path searches of `host:paths`.
    pub paths: crate::kernel::paths::Paths,
    pub diagnostics: crate::kernel::profiler::Diagnostics,
    pub tick: u64,
    /// What the settings of the worlds keep between ticks.
    pub play: crate::kernel::pause::PlayState,
    pub cfg: KernelConfig,
    pub stats: Arc<KernelStats>,
    pub facts: Arc<crate::model::InstanceFacts>,
    pub tick_times: crate::kernel::instance_facts::TickTimes,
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
    /// The functions of the data packs and the one that runs.
    pub functions: crate::kernel::commands::function::FunctionState,
    /// The search of `/locate` that runs.
    pub locating: Option<crate::kernel::commands::Locating>,
    /// The structures that are placed beside the ticks.
    pub(crate) placements: crate::kernel::commands::Placements,
    /// What the command line that runs now started and answers later.
    pub(crate) held: Option<crate::kernel::commands::Held>,
    /// The day cycle of each world.
    pub clocks: crate::kernel::clock::Clocks,
    /// The game rules of each world.
    pub rules: crate::kernel::rules::WorldRules,
    /// The world border of each world.
    pub borders: crate::kernel::border::Borders,
    /// The weather of the worlds, and what each player was told of it.
    pub weather: crate::kernel::weather::WorldWeather,
    /// The runs of `pregenerate`.
    pub pregeneration: crate::kernel::pregen::Pregeneration,
    /// Failing saves, the free space and the backup that runs.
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
        let _tick = tracing::info_span!(parent: None, "minecraft.tick", minecraft.tick.number = self.tick + 1).entered();
        self.begin_tick();
        self.tick += 1;
        self.stats.set_tick(self.tick);
        self.worlds.set_timer_tick(self.tick);
        self.apply_added_keys();
        tracing::info_span!("minecraft.tick.prepare")
            .in_scope(|| self.timed("prepare", Self::prepare));
        let events = tracing::info_span!("minecraft.tick.events").entered();
        let events_began = crate::kernel::replay::clock::now();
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
        self.stats.steps.add("events", events_began.elapsed());
        drop(events);
        let autosave = tracing::info_span!("minecraft.tick.worlds").in_scope(|| self.tick_world());
        tracing::info_span!("minecraft.tick.systems")
            .in_scope(|| self.timed("systems", Self::run_systems));
        let send = tracing::info_span!("minecraft.tick.send").entered();
        let send_began = crate::kernel::replay::clock::now();
        self.settle_traps();
        self.apply_requests();
        self.let_go();
        // After the plugins of this tick, so a reload never leaves a tick without their recipes.
        self.apply_recipe_edits();
        // What entities and systems did to claimed blocks, still in this tick.
        self.run_claimed();
        self.publish_reads();
        self.flush_blocks();
        self.tick_senses();
        self.track_entities();
        self.count_item_flow();
        self.stats.steps.add("send", send_began.elapsed());
        drop(send);
        let save = tracing::info_span!("minecraft.tick.save").entered();
        self.autosave_players();
        self.end_autosave(autosave);
        self.periodic_saves();
        self.watch_saves();
        // Last, so a backup holds the worlds as this tick leaves them.
        self.tick_backup();
        drop(save);
        self.close_tap();
        self.mark_tick();
        self.publish_gauges();
    }
}
