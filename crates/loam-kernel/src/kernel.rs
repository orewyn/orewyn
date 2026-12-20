//! The kernel thread: a 20 TPS loop.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use loam_contracts::Registry;
use loam_model::{EdgeEvents, WorldSet};
use loam_plugin::Resolved;

use crate::EventSettings;
use crate::events::Catalog;
use crate::events::inspector::Inspector;

use crate::handles::SharedHandles;
use crate::slot::PluginSlot;
use crate::store::Store;
use crate::tick::State;
use crate::world_plugin::WorldPlugin;
use crate::worlds::Worlds;

/// Kernel settings.
#[derive(Debug, Clone, Copy)]
pub struct KernelConfig {
    /// Time between ticks. 50 ms is 20 TPS.
    pub tick: Duration,
    /// Most status requests decided in one tick.
    pub status_batch: usize,
    /// Traps before a plugin is disabled.
    pub traps_before_disable: u32,
    /// Most plugin copies at world scope, over all worlds.
    pub max_copies: usize,
    /// The player limit. A login that would pass it is refused at apply.
    pub max_players: u32,
}

impl Default for KernelConfig {
    fn default() -> Self {
        Self {
            tick: Duration::from_millis(50),
            status_batch: 256,
            traps_before_disable: 3,
            max_copies: 256,
            max_players: 20,
        }
    }
}

/// What a test or an operator can read from outside the thread.
#[derive(Debug, Default)]
pub struct KernelStats {
    ticks: AtomicU64,
    busy_ns: AtomicU64,
    disabled: Mutex<Vec<(String, String)>>,
    inspector: Mutex<Option<Arc<Inspector>>>,
}

impl KernelStats {
    pub(crate) fn add_busy(&self, took: Duration) {
        self.busy_ns.fetch_add(
            u64::try_from(took.as_nanos()).unwrap_or(u64::MAX),
            Ordering::Relaxed,
        );
    }

    /// Time the kernel thread has spent running ticks, for benchmarks.
    #[must_use]
    pub fn busy(&self) -> Duration {
        Duration::from_nanos(self.busy_ns.load(Ordering::Relaxed))
    }

    pub(crate) fn set_tick(&self, tick: u64) {
        self.ticks.store(tick, Ordering::Relaxed);
    }

    pub(crate) fn disabled(&self, plugin: String, why: String) {
        if let Ok(mut d) = self.disabled.lock() {
            d.push((plugin, why));
        }
    }

    pub(crate) fn set_inspector(&self, i: Arc<Inspector>) {
        if let Ok(mut slot) = self.inspector.lock() {
            *slot = Some(i);
        }
    }

    /// The event inspector.
    #[must_use]
    pub fn inspector(&self) -> Option<Arc<Inspector>> {
        self.inspector.lock().ok().and_then(|i| i.clone())
    }

    /// Ticks run so far.
    #[must_use]
    pub fn ticks(&self) -> u64 {
        self.ticks.load(Ordering::Relaxed)
    }

    /// The plugins turned off while running, with the reason.
    #[must_use]
    pub fn disabled_plugins(&self) -> Vec<(String, String)> {
        self.disabled.lock().map(|d| d.clone()).unwrap_or_default()
    }
}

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
    /// Settings.
    pub config: KernelConfig,
    /// The event pipeline.
    pub events_settings: EventSettings,
}

/// A running kernel.
pub struct Kernel {
    stop: Arc<AtomicBool>,
    stats: Arc<KernelStats>,
    thread: Option<JoinHandle<()>>,
}

impl Kernel {
    /// Starts the tick loop on its own thread.
    ///
    /// # Errors
    ///
    /// Fails if the thread cannot start.
    pub fn start(mut parts: KernelParts) -> std::io::Result<Self> {
        parts
            .slots
            .sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        let stop = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(KernelStats::default());
        let inspector = Arc::new(Inspector::new(&parts.events_settings.inspector));
        stats.set_inspector(Arc::clone(&inspector));
        let catalog = Catalog::build(
            parts
                .slots
                .iter()
                .map(|s| &s.manifest)
                .chain(parts.world_plugins.iter().map(|w| &w.manifest)),
        );
        let rank = parts
            .events_settings
            .rank
            .iter()
            .enumerate()
            .map(|(i, p)| (p.clone(), u32::try_from(i).unwrap_or(u32::MAX)))
            .collect();
        let mut st = State {
            catalog,
            inspector,
            next_event: 0,
            deferred: Vec::new(),
            reserved: std::collections::BTreeSet::new(),
            pending_joins: Vec::new(),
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
            worlds: parts.worlds,
            members: BTreeMap::new(),
            world_plugins: parts.world_plugins,
            pending_events: Vec::new(),
            inboxes: BTreeMap::new(),
            trap_totals: BTreeMap::new(),
            tick: 0,
            cfg: parts.config,
            stats: Arc::clone(&stats),
        };
        st.define_host_components();
        for w in &parts.world_set.worlds {
            st.load_world(w, true);
        }
        let flag = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("loam-kernel".to_owned())
            .spawn(move || run(&mut st, &flag))?;
        Ok(Self {
            stop,
            stats,
            thread: Some(thread),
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
    let mut next = Instant::now() + interval;
    while !stop.load(Ordering::Relaxed) {
        let started = Instant::now();
        state.run_tick();
        let took = started.elapsed();
        state.stats.add_busy(took);
        if took > interval {
            tracing::warn!(?took, "a tick took longer than {interval:?}");
        }
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
            next += interval;
        } else {
            next = now + interval;
        }
    }
}
