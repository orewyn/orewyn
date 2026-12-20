//! The kernel thread: a 20 TPS loop.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use loam_contracts::Registry;
use loam_model::{EdgeEvents, WorldSet};
use loam_plugin::Resolved;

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
}

impl Default for KernelConfig {
    fn default() -> Self {
        Self {
            tick: Duration::from_millis(50),
            status_batch: 256,
            traps_before_disable: 3,
            max_copies: 256,
        }
    }
}

/// What a test or an operator can read from outside the thread.
#[derive(Debug, Default)]
pub struct KernelStats {
    ticks: AtomicU64,
    disabled: Mutex<Vec<(String, String)>>,
}

impl KernelStats {
    pub(crate) fn set_tick(&self, tick: u64) {
        self.ticks.store(tick, Ordering::Relaxed);
    }

    pub(crate) fn disabled(&self, plugin: String, why: String) {
        if let Ok(mut d) = self.disabled.lock() {
            d.push((plugin, why));
        }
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
        let mut st = State {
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
