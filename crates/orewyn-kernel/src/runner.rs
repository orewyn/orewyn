//! The kernel thread: a 20 TPS loop.

mod declared;
mod run;

use std::collections::BTreeMap;
use std::sync::{Arc, atomic::AtomicBool, atomic::Ordering};
use std::thread::JoinHandle;

use crate::model::{EdgeEvents, WorldSet};
use orewyn_contracts::Resolved;
use orewyn_contracts::contracts::Registry;

use crate::kernel::EventSettings;
use crate::kernel::config::KernelConfig;
use crate::kernel::events::inspector::Inspector;
use crate::kernel::handles::SharedHandles;
use crate::kernel::store::Store;
use crate::kernel::tick::{State, pool};
use crate::kernel::worlds::Worlds;
use crate::kernel::{actions, blocks, chunks, portals};
use crate::kernel::{replay::Recorder, slot::PluginSlot, stats::KernelStats};

/// What the kernel needs to start.
pub struct KernelParts {
    /// The edge's queues.
    pub events: EdgeEvents,
    /// The plugins, sorted by plugin ID.
    pub slots: Vec<PluginSlot>,
    /// The resolved dependency graph.
    pub graph: Resolved,
    /// The contract registry that plugins provide into.
    pub registry: Arc<Registry>,
    /// The handle table that the registry checks.
    pub handles: SharedHandles,
    /// The worlds that plugins reach, shared with the plugin host.
    pub worlds: Arc<Worlds>,
    /// The persistent worlds.
    pub world_set: WorldSet,
    /// The worlds that load chunks, by world ID. Other worlds send no chunks.
    pub chunk_worlds: BTreeMap<String, chunks::ChunkWorld>,
    /// What temporary worlds are made from.
    pub templates: chunks::TemplateWorlds,
    /// The rules of players.
    pub players: crate::kernel::PlayerSettings,
    /// Settings.
    pub config: KernelConfig,
    /// The event pipeline.
    pub events_settings: EventSettings,
    /// Where to record the ticks, if anywhere.
    pub recording: Option<Recording>,
    /// The settings of the commands and what they act on.
    pub commands: crate::kernel::CommandEnv,
    /// Where reload sets arrive, if the instance reloads.
    pub reload: Option<crate::kernel::reload::ReloadReceiver>,
}

/// A recording of the ticks ([`crate::kernel::replay`]).
pub struct Recording {
    /// Takes the tick records.
    pub recorder: Recorder,
    /// Keep the outputs as text too, not only their digest.
    pub full: bool,
}

/// A running kernel.
pub struct Kernel {
    stop: Arc<AtomicBool>,
    stats: Arc<KernelStats>,
    thread: Option<JoinHandle<()>>,
    /// The worlds that it runs.
    pub worlds: Arc<Worlds>,
}

impl Kernel {
    /// Starts the tick loop on its own thread.
    ///
    /// # Errors
    ///
    /// Fails if the thread cannot start.
    pub fn start(parts: KernelParts) -> std::io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(KernelStats::default());
        let (worlds, mut st) = (Arc::clone(&parts.worlds), build_state(parts, &stats));
        if st.cfg.held_start {
            stats.pace().hold_start();
        }
        let flag = Arc::clone(&stop);
        let thread = pool::spawn_thread("orewyn-kernel", move || run::run(&mut st, &flag))?;
        Ok(Self {
            stop,
            stats,
            thread: Some(thread),
            worlds,
        })
    }

    /// What the kernel reports.
    #[must_use]
    pub fn stats(&self) -> Arc<KernelStats> {
        Arc::clone(&self.stats)
    }

    /// Stops after the current tick and waits for the thread.
    pub fn shutdown(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn tap(r: Recording) -> crate::kernel::replay::Tap {
    crate::kernel::replay::Tap::new(r.full, Some(r.recorder))
}

/// The event inspector, which the statistics read too.
fn inspector(parts: &KernelParts, stats: &KernelStats) -> Arc<Inspector> {
    let inspector = Arc::new(Inspector::new(&parts.events_settings.inspector));
    stats.set_inspector(Arc::clone(&inspector));
    inspector
}

fn inventories(players: &crate::kernel::PlayerSettings) -> crate::kernel::inventory::Inventories {
    crate::kernel::inventory::Inventories {
        data: Arc::clone(&players.items),
        maps: players.maps.clone().map(|store| {
            let shelf = crate::kernel::maps::MapShelf::new(store);
            Arc::new(shelf.with_rules(Arc::clone(&players.map_rules)))
        }),
        ..Default::default()
    }
}

/// What a new state does before its first tick.
fn start(st: &mut State, world_set: &WorldSet) {
    st.share_settings();
    st.define_host_components();
    st.route();
    st.publish_plugins();
    st.load_persistent(world_set);
    st.load_saved_scoreboard();
    st.start_commands();
    st.publish_templates();
}

/// Builds the state of a kernel: the store, the host components, the worlds.
#[expect(
    clippy::too_many_lines,
    reason = "one line for each field of the state"
)]
pub(crate) fn build_state(mut parts: KernelParts, stats: &Arc<KernelStats>) -> State {
    let catalog = declared::declared(&mut parts);
    (parts.worlds).keep_command_storage(parts.players.command_storage.clone());
    let mut st = State {
        acts: crate::kernel::acts::Acts::default(),
        entity_acts: crate::kernel::entity_acts::EntityActs::default(),
        inspector: inspector(&parts, stats),
        pool: Arc::new(declared::pool(&parts.config)),
        tick_times: crate::kernel::instance_facts::TickTimes::default(),
        routes: Arc::default(),
        trapped: crate::kernel::TrapSignal::default(),
        paths: crate::kernel::paths::Paths::default(),
        catalog: Arc::new(catalog),
        next_event: 0,
        deferred: Vec::new(),
        places: crate::kernel::places::Places::default(),
        pending_joins: Vec::new(),
        actions: actions::Actions::default(),
        melee: crate::kernel::melee::Melee::default(),
        deaths: crate::kernel::death::Deaths::default(),
        rest: crate::kernel::rest::Rest::default(),
        changes: Vec::new(),
        projectiles: crate::kernel::projectiles::Projectiles::default(),
        blocks: blocks::Blocks::default(),
        inventories: inventories(&parts.players),
        charts: crate::kernel::maps::Charts::default(),
        player_settings: Arc::new(parts.players),
        play: crate::kernel::pause::PlayState::default(),
        ticking: Arc::default(),
        sends: BTreeMap::new(),
        statistics: BTreeMap::new(),
        news: crate::kernel::plugin_progress::News::default(),
        advancements: BTreeMap::new(),
        bodies: crate::kernel::store::Noted::default(),
        cameras: crate::kernel::store::Noted::default(),
        moves: crate::kernel::movement::Moves::default(),
        tracking: crate::kernel::tracking::Tracking::default(),
        vibrations: crate::kernel::vibrations::Vibrations::default(),
        entities: crate::kernel::entities::Entities::default(),
        reads: crate::kernel::reads::Reads::default(),
        npcs: crate::kernel::npcs::Npcs::default(),
        offered: crate::kernel::packs::Offered::default(),
        fakes: crate::kernel::fakes::Fakes::default(),
        rank: declared::ranks(&parts.events_settings.rank),
        bands: parts.events_settings.bands.clone(),
        max_child_depth: parts.events_settings.max_child_depth,
        store: Store::new(),
        staged: crate::kernel::store::Staged::default(),
        handles: parts.handles,
        events: parts.events,
        slots: parts.slots,
        claims: crate::kernel::claims::Claims::default(),
        graph: parts.graph,
        registry: parts.registry,
        players: BTreeMap::new(),
        clients: BTreeMap::new(),
        worlds: Arc::clone(&parts.worlds),
        activity: crate::kernel::region::Activity::new(parts.config.simulation_distance),
        spawning: crate::kernel::entities::spawning::Scratch::default(),
        members: BTreeMap::new(),
        roster: Arc::default(),
        world_names: crate::kernel::events::WorldNames::default(),
        chunks: chunks::build(parts.chunk_worlds, &parts.worlds),
        templates: parts.templates,
        streams: BTreeMap::new(),
        portals: portals::Portals::default(),
        reload: parts.reload,
        commands: Arc::new(parts.commands),
        addresses: BTreeMap::new(),
        plugin_commands: Arc::default(),
        spec_tables: Arc::default(),
        consoles: crate::kernel::commands::Consoles::default(),
        asked: crate::kernel::commands::Runs::default(),
        locating: None,
        placements: crate::kernel::commands::Placements::default(),
        held: None,
        lookups: crate::kernel::commands::Lookups::default(),
        functions: crate::kernel::commands::function::FunctionState::default(),
        clocks: crate::kernel::clock::Clocks::default(),
        rules: crate::kernel::rules::WorldRules::default(),
        borders: crate::kernel::border::Borders::default(),
        weather: crate::kernel::weather::WorldWeather::default(),
        pregeneration: crate::kernel::pregen::Pregeneration::default(),
        health: crate::kernel::save_health::SaveHealth::default(),
        parked: BTreeMap::new(),
        pending_events: Vec::new(),
        data_load: true,
        inboxes: BTreeMap::new(),
        diagnostics: crate::kernel::profiler::Diagnostics::default(),
        tick: 0,
        cfg: parts.config,
        stats: Arc::clone(stats),
        tap: parts.recording.map(tap),
        intake: crate::kernel::tick::intake::Intake::default(),
        backlog: Vec::new(),
    };
    start(&mut st, &parts.world_set);
    st
}
