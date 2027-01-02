//! One tick: drain the edge queues, raise the events, run them through the
//! pipeline, call each plugin that has queries or messages, answer the edge.

pub(crate) mod beside;
mod events;
mod gauges;
pub(crate) mod intake;
mod names;
mod phases;
pub mod pool;
mod raise;
mod stances;
mod views;
pub(crate) mod world;

pub use names::{JOIN, LOGIN, LOOT_LOAD, PING, RECIPE_LOAD, SWITCH, TICK};

use std::{collections::BTreeMap, sync::Arc};

use crate::model::{EdgeEvents, PlayerCommand};
use orewyn_contracts::contracts::Registry;
use orewyn_contracts::{Band, PluginId, Resolved};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::kernel::config::KernelConfig;
use crate::kernel::events::wire::JoinInfo;
use crate::kernel::events::{Catalog, Origin, WorldNames, chain::New, inspector::Inspector};
use crate::kernel::plugin::{HostMessage, WorldEvent};
use crate::kernel::store::{EntityId, Store};
use crate::kernel::{handles::SharedHandles, worlds::Worlds};
use crate::kernel::{slot::PluginSlot, stats::KernelStats};

/// Everything the tick loop owns.
pub(crate) struct State {
    pub store: Store,
    /// What the steps of the simulation do to the store, until each step ends.
    pub staged: crate::kernel::store::Staged,
    pub handles: SharedHandles,
    pub events: EdgeEvents,
    pub slots: Vec<PluginSlot>,
    /// The blocks that plugins claim.
    pub claims: crate::kernel::claims::Claims,
    pub graph: Resolved,
    pub registry: Arc<Registry>,
    pub players: BTreeMap<Uuid, EntityId>,
    /// `players` and `members` as one list that no step changes.
    pub(crate) roster: Arc<crate::kernel::presence::roster::Roster>,
    pub clients: BTreeMap<EntityId, mpsc::Sender<PlayerCommand>>,
    pub worlds: Arc<Worlds>,
    /// The workers, the threads of the chunks and those of the plugins.
    pub pool: Arc<pool::Pool>,
    /// What is known about the loaded plugins without asking them.
    pub(crate) routes: Arc<crate::kernel::routes::Routes>,
    /// Raised by a plugin that trapped.
    pub(crate) trapped: crate::kernel::TrapSignal,
    /// Player positions and the sections of each world that are active.
    pub activity: crate::kernel::region::Activity,
    /// What the spawn cycle keeps from one tick to the next.
    pub spawning: crate::kernel::entities::spawning::Scratch,
    /// The partition: the world of each player entity.
    pub members: BTreeMap<EntityId, String>,
    /// The world names that events share.
    pub world_names: WorldNames,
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
    pub parked: BTreeMap<PluginId, (String, Vec<u8>)>,
    pub pending_events: Vec<WorldEvent>,
    /// Whether the next tick asks plugins for their loot, recipe and advancement edits.
    pub data_load: bool,
    pub pending_joins: Vec<JoinInfo>,
    /// The rules of players, from the config.
    pub player_settings: Arc<crate::kernel::PlayerSettings>,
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
    /// The listeners of plugins and the vibrations on their way to them.
    pub(crate) vibrations: crate::kernel::vibrations::Vibrations,
    /// The spectators that view through an entity.
    pub cameras: crate::kernel::spectate::Cameras,
    /// The other entities.
    pub entities: crate::kernel::entities::Entities,
    /// What plugins were given of the entities after the last tick.
    pub reads: crate::kernel::reads::Reads,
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
    pub entity_acts: crate::kernel::entity_acts::EntityActs,
    /// Who fights whom: health, cooldowns and the hits that wait.
    pub melee: crate::kernel::melee::Melee,
    pub deaths: crate::kernel::death::Deaths,
    pub rest: crate::kernel::rest::Rest,
    /// The changes of players that wait for their events.
    pub changes: crate::kernel::changes::Changes,
    pub projectiles: crate::kernel::projectiles::Projectiles,
    /// What players carry, their open screens and the furnaces that burn.
    pub inventories: crate::kernel::inventory::Inventories,
    /// Who has which filled map.
    pub charts: crate::kernel::maps::Charts,
    /// The answers of host services and the due timers that wait for each plugin.
    pub inboxes: BTreeMap<String, Vec<HostMessage>>,
    /// The path searches of `host:paths`.
    pub paths: crate::kernel::paths::Paths,
    pub diagnostics: crate::kernel::profiler::Diagnostics,
    pub tick: u64,
    /// What the settings of the worlds keep between ticks.
    pub play: crate::kernel::pause::PlayState,
    /// The tick rate, and whether the game stands still.
    pub(crate) ticking: Arc<crate::kernel::ticking::Ticking>,
    /// The sends of this tick, by player, for the recording.
    pub sends: BTreeMap<EntityId, crate::kernel::replay::Sends>,
    pub cfg: KernelConfig,
    pub stats: Arc<KernelStats>,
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
    pub commands: Arc<crate::kernel::CommandEnv>,
    /// The address each player connected from.
    pub addresses: BTreeMap<EntityId, std::net::IpAddr>,
    /// The commands that plugins add, as of the last load.
    pub(crate) plugin_commands: Arc<[crate::kernel::commands::PluginCommand]>,
    /// The command tables made of the built-in and plugin commands.
    pub(crate) spec_tables: Arc<crate::kernel::commands::SpecTables>,
    /// The plugin commands of the console and RCON that are not answered yet.
    pub consoles: crate::kernel::commands::Consoles,
    pub asked: crate::kernel::commands::Runs,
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
    /// What is taken in between ticks and between steps.
    pub intake: intake::Intake,
    pub(crate) backlog: Vec<(String, crate::kernel::worlds::Op)>,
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
        self.intake.point = 0;
        self.timed("begin", Self::begin_tick);
        self.tick += 1;
        self.stats.set_tick(self.tick);
        self.worlds.set_timer_tick(self.tick);
        self.timed("added_keys", Self::apply_added_keys);
        self.timed("intake", |st| st.take_sent_in(usize::MAX));
        tracing::info_span!("minecraft.tick.prepare")
            .in_scope(|| self.timed("prepare", Self::prepare));
        self.timed("resume", Self::resume_paused);
        self.timed("permissions", Self::ask_permissions_again);
        self.timed("answers", Self::give_waiting_answers);
        tracing::info_span!("minecraft.tick.events").in_scope(|| self.run_events());
        self.timed("ops", Self::apply_ops);
        let autosave = tracing::info_span!("minecraft.tick.worlds").in_scope(|| self.tick_world());
        tracing::info_span!("minecraft.tick.systems")
            .in_scope(|| self.step("systems", Self::run_systems));
        self.next_point();
        let send = tracing::info_span!("minecraft.tick.send").entered();
        self.timed("traps", Self::settle_traps);
        self.timed("requests", Self::apply_requests);
        self.timed("let_go", Self::let_go);
        // After the plugins of this tick, so a reload never leaves a tick without their recipes.
        self.timed("recipes", Self::apply_recipe_edits);
        self.timed("data_swap", Self::apply_data_swap);
        // What entities and systems did to claimed blocks, still in this tick.
        self.timed("claimed", Self::run_claimed);
        self.timed("seal_writes", |st| st.worlds.seal_writes());
        self.timed("publish", Self::publish_reads);
        self.timed("block_flush", Self::flush_blocks);
        self.timed("senses", Self::tick_senses);
        self.timed("player_tracking", Self::track_entities);
        self.timed("item_flow", Self::count_item_flow);
        drop(send);
        let save = tracing::info_span!("minecraft.tick.save").entered();
        self.timed("autosave_players", Self::autosave_players);
        self.timed("end_autosave", |st| st.end_autosave(autosave));
        self.timed("periodic_saves", Self::periodic_saves);
        self.timed("watch_saves", Self::watch_saves);
        // Last, so a backup holds the worlds as this tick leaves them.
        self.timed("backup", Self::tick_backup);
        drop(save);
        self.timed("tap", Self::close_tap);
        self.timed("tick_view", Self::publish_tick_view);
        self.timed("mark", |st| st.mark_tick());
        self.timed("gauges", Self::publish_gauges);
    }
}
