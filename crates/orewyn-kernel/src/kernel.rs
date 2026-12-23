//! The kernel thread: a 20 TPS loop.

mod declared;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use orewyn_contracts::Registry;
use orewyn_model::{EdgeEvents, WorldSet};
use orewyn_plugin::Resolved;

use crate::EventSettings;
use crate::config::KernelConfig;
use crate::events::inspector::Inspector;

use crate::handles::SharedHandles;
use crate::replay::{Recorder, Stepper, clock};
use crate::slot::PluginSlot;
use crate::stats::KernelStats;
use crate::store::Store;
use crate::tick::State;
use crate::world_plugin::WorldPlugin;
use crate::worlds::Worlds;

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
    /// The world-scope plugins, which get a copy in each world they are enabled in.
    pub world_plugins: Vec<WorldPlugin>,
    /// The worlds that plugins reach, shared with the plugin host.
    pub worlds: Arc<Worlds>,
    /// The persistent worlds.
    pub world_set: WorldSet,
    /// The worlds that load chunks, by world ID. Other worlds send no chunks.
    pub chunk_worlds: BTreeMap<String, crate::chunks::ChunkWorld>,
    /// What temporary worlds are made from.
    pub templates: crate::chunks::TemplateWorlds,
    /// The rules of players.
    pub players: crate::PlayerSettings,
    /// Settings.
    pub config: KernelConfig,
    /// The event pipeline.
    pub events_settings: EventSettings,
    /// Where to record the ticks, if anywhere.
    pub recording: Option<Recording>,
    /// The settings of the commands and what they act on.
    pub commands: crate::CommandEnv,
    /// Where reload sets arrive, if the instance reloads.
    pub reload: Option<crate::reload::ReloadReceiver>,
}

/// A recording of the ticks ([`crate::replay`]).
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
    pub(crate) worlds: Arc<Worlds>,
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
        let flag = Arc::clone(&stop);
        let thread = crate::tick::pool::spawn_thread("orewyn-kernel", move || run(&mut st, &flag))?;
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

fn run(state: &mut State, stop: &AtomicBool) {
    let interval = state.cfg.tick;
    let mut next = clock::now() + interval;
    while !stop.load(Ordering::Relaxed) {
        if state.held() {
            std::thread::sleep(std::time::Duration::from_millis(1));
            next = clock::now() + interval;
            continue;
        }
        let started = clock::now();
        state.run_tick();
        let took = started.elapsed();
        state.stats.add_busy(took);
        if took > interval {
            tracing::warn!(?took, "a tick took longer than {interval:?}");
        }
        let now = clock::now();
        if next > now {
            std::thread::sleep(next - now);
            next += interval;
        } else {
            next = now + interval;
        }
    }
    state.stow_all();
    state.save_players();
    state.flush_chunks();
    state.save_clocks();
    state.save_borders();
}

fn tap(r: Recording) -> crate::replay::Tap {
    crate::replay::Tap::new(r.full, Some(r.recorder))
}

/// The rank of each plugin, by its place in the list of the config.
fn ranks(list: &[orewyn_plugin::PluginId]) -> BTreeMap<orewyn_plugin::PluginId, u32> {
    list.iter()
        .enumerate()
        .map(|(i, p)| (p.clone(), u32::try_from(i).unwrap_or(u32::MAX)))
        .collect()
}

/// Builds the state of a kernel: the store, the host components, the worlds.
fn build_state(mut parts: KernelParts, stats: &Arc<KernelStats>) -> State {
    parts
        .slots
        .sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    let inspector = Arc::new(Inspector::new(&parts.events_settings.inspector));
    stats.set_inspector(Arc::clone(&inspector));
    let rank = ranks(&parts.events_settings.rank);
    let (catalog, components) = declared::declared(&parts);
    let mut st = State {
        pool: declared::pool(parts.config.workers),
        pace: crate::tick::pool::Pace::default(),
        components,
        absorbed: BTreeMap::new(),
        catalog: Arc::new(catalog),
        inspector,
        next_event: 0,
        deferred: Vec::new(),
        reserved: std::collections::BTreeSet::new(),
        pending_joins: Vec::new(),
        actions: crate::actions::Actions::default(),
        blocks: crate::blocks::Blocks::default(),
        inventories: crate::inventory::Inventories {
            data: Arc::clone(&parts.players.items),
            ..Default::default()
        },
        player_settings: parts.players,
        bodies: BTreeMap::new(),
        moves: BTreeMap::new(),
        tracking: crate::tracking::Tracking::default(),
        entities: crate::entities::Entities::default(),
        npcs: crate::npcs::Npcs::default(),
        rank,
        bands: parts.events_settings.bands.clone(),
        max_child_depth: parts.events_settings.max_child_depth,
        store: Store::new(),
        handles: parts.handles,
        events: parts.events,
        slots: parts.slots,
        graph: parts.graph,
        registry: parts.registry,
        players: BTreeMap::new(),
        clients: BTreeMap::new(),
        worlds: Arc::clone(&parts.worlds),
        parts: crate::partition::Partitions::new(
            crate::region::Settings {
                buffer: parts.config.merge_buffer,
                split_delay: parts.config.split_delay,
            },
            parts.config.simulation_distance,
        ),
        members: BTreeMap::new(),
        world_plugins: parts.world_plugins,
        chunks: crate::chunks::build(parts.chunk_worlds, &parts.worlds),
        templates: parts.templates,
        streams: BTreeMap::new(),
        portals: crate::portals::Portals::default(),
        reload: parts.reload,
        commands: parts.commands,
        addresses: BTreeMap::new(),
        plugin_commands: Vec::new(),
        console_answer: None,
        locating: None,
        clocks: crate::clock::Clocks::default(),
        rules: crate::rules::WorldRules::default(),
        borders: crate::border::Borders::default(),
        parked: BTreeMap::new(),
        pending_events: Vec::new(),
        loot_load: true,
        inboxes: BTreeMap::new(),
        trap_totals: BTreeMap::new(),
        tick: 0,
        cfg: parts.config,
        stats: Arc::clone(stats),
        tap: parts.recording.map(tap),
    };
    st.share_settings();
    st.define_host_components();
    st.publish_plugins();
    st.load_persistent(&parts.world_set);
    st.publish_commands();
    st.publish_templates();
    st
}

impl Stepper {
    /// Builds a kernel that the caller drives tick by tick, with no thread,
    /// no pacing and no recorder. `full` keeps the outputs of each tick as
    /// text in its record.
    #[must_use]
    pub fn new(mut parts: KernelParts, full: bool) -> Self {
        parts.recording = None;
        let mut state = build_state(parts, &Arc::new(KernelStats::default()));
        state.tap = Some(crate::replay::Tap::new(full, None));
        Self { state }
    }
}
