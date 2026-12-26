//! What a test or an operator can read from the kernel thread.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::kernel::events::inspector::Inspector;
use crate::telemetry::Instruments;

/// Most tick durations kept between two reads.
const MAX_TICK_SAMPLES: usize = 20_000;

/// The sizes of the instance after a tick.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Gauges {
    /// Players online.
    pub players: u64,
    /// Chunks in memory.
    pub chunks: u64,
    /// Entities in the store.
    pub entities: u64,
    /// Living mobs among them.
    pub mobs: u64,
}

/// What one plugin's tick calls cost so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PluginTime {
    /// Calls made.
    pub calls: u64,
    /// Time in them.
    pub ns: u64,
}

/// What a test or an operator can read from outside the thread.
#[derive(Debug, Default)]
pub struct KernelStats {
    ticks: AtomicU64,
    players: AtomicU64,
    busy_ns: AtomicU64,
    tick_ns: Mutex<Vec<u64>>,
    pub(crate) steps: crate::kernel::step_times::StepTimes,
    /// Where the duration of each tick is recorded; empty without metrics.
    instruments: OnceLock<Instruments>,
    chunks: AtomicU64,
    entities: AtomicU64,
    mobs: AtomicU64,
    plugin_time: Mutex<BTreeMap<String, PluginTime>>,
    plugins: Mutex<Vec<String>>,
    disabled: Mutex<Vec<(String, String)>>,
    failing: Mutex<Vec<(String, String)>>,
    critical: Mutex<Vec<(String, String)>>,
    inspector: Mutex<Option<Arc<Inspector>>>,
    pace: crate::kernel::pace::Pace,
    stop: tokio::sync::Notify,
    pub(crate) saves: crate::kernel::save_health::SaveStats,
    pub(crate) liveness: crate::kernel::liveness::Liveness,
}

impl KernelStats {
    pub(crate) fn add_busy(&self, took: Duration) {
        let ns = u64::try_from(took.as_nanos()).unwrap_or(u64::MAX);
        self.busy_ns.fetch_add(ns, Ordering::Relaxed);
        if let Some(instruments) = self.instruments.get() {
            instruments.tick(took);
        }
        if let Ok(mut t) = self.tick_ns.lock() {
            // One clock read for each tick; the list is bounded, and whoever
            // reads the stats empties it ([ADR-0055](../../docs/adr/ADR-0055-metrics-feature-and-counting-allocator.md)).
            if t.len() < MAX_TICK_SAMPLES {
                t.push(ns);
            }
        }
    }

    /// The duration of each tick, in nanoseconds, since the last call.
    #[must_use]
    pub fn take_tick_ns(&self) -> Vec<u64> {
        self.tick_ns
            .lock()
            .map(|mut t| std::mem::take(&mut *t))
            .unwrap_or_default()
    }

    /// The time of each step of the ticks, for benchmarks.
    #[must_use]
    pub const fn steps(&self) -> &crate::kernel::step_times::StepTimes {
        &self.steps
    }

    /// Time the kernel thread has spent running ticks, for benchmarks.
    #[must_use]
    pub fn busy(&self) -> Duration {
        Duration::from_nanos(self.busy_ns.load(Ordering::Relaxed))
    }

    /// Records each tick from now on. The first call counts.
    pub(crate) fn measure(&self, instruments: Instruments) {
        let _ = self.instruments.set(instruments);
    }

    pub(crate) fn set_gauges(&self, g: Gauges) {
        self.players.store(g.players, Ordering::Relaxed);
        self.chunks.store(g.chunks, Ordering::Relaxed);
        self.entities.store(g.entities, Ordering::Relaxed);
        self.mobs.store(g.mobs, Ordering::Relaxed);
    }

    /// The sizes of the instance after the last tick.
    #[must_use]
    pub fn gauges(&self) -> Gauges {
        Gauges {
            players: self.players.load(Ordering::Relaxed),
            chunks: self.chunks.load(Ordering::Relaxed),
            entities: self.entities.load(Ordering::Relaxed),
            mobs: self.mobs.load(Ordering::Relaxed),
        }
    }

    pub(crate) fn add_plugin_time(&self, plugin: &str, took: Duration) {
        let ns = u64::try_from(took.as_nanos()).unwrap_or(u64::MAX);
        if let Ok(mut all) = self.plugin_time.lock() {
            if !all.contains_key(plugin) {
                all.insert(plugin.to_owned(), PluginTime::default());
            }
            if let Some(t) = all.get_mut(plugin) {
                t.calls = t.calls.saturating_add(1);
                t.ns = t.ns.saturating_add(ns);
            }
        }
    }

    /// The cost of each plugin's tick calls, by plugin ID.
    #[must_use]
    pub fn plugin_time(&self) -> BTreeMap<String, PluginTime> {
        self.plugin_time
            .lock()
            .map(|t| t.clone())
            .unwrap_or_default()
    }

    pub(crate) fn set_plugins(&self, plugins: Vec<String>) {
        if let Ok(mut p) = self.plugins.lock() {
            *p = plugins;
        }
    }

    /// The plugins in the schedule, sorted. Empty when the list is being
    /// written: this never blocks, so a panic hook may call it.
    #[must_use]
    pub fn plugins(&self) -> Vec<String> {
        self.plugins
            .try_lock()
            .map(|p| p.clone())
            .unwrap_or_default()
    }

    pub(crate) fn set_tick(&self, tick: u64) {
        self.ticks.store(tick, Ordering::Relaxed);
    }

    /// Players in the kernel after the last tick.
    #[must_use]
    pub fn players(&self) -> u64 {
        self.players.load(Ordering::Relaxed)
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

    pub(crate) fn request_stop(&self) {
        // Stores a permit, so a wait that starts later still ends.
        self.stop.notify_one();
    }

    /// Waits until the `stop` command ran.
    pub async fn stop_requested(&self) {
        self.stop.notified().await;
    }

    /// The event inspector.
    #[must_use]
    pub fn inspector(&self) -> Option<Arc<Inspector>> {
        self.inspector.lock().ok().and_then(|i| i.clone())
    }

    /// What is known about saves.
    #[must_use]
    pub const fn saves(&self) -> &crate::kernel::save_health::SaveStats {
        &self.saves
    }

    /// The controls of a test harness over the tick loop.
    #[must_use]
    pub const fn pace(&self) -> &crate::kernel::pace::Pace {
        &self.pace
    }

    /// Ticks run so far.
    #[must_use]
    pub fn ticks(&self) -> u64 {
        self.ticks.load(Ordering::Relaxed)
    }

    pub(crate) fn set_failing(&self, plugins: Vec<(String, String)>) {
        if let Ok(mut f) = self.failing.lock() {
            *f = plugins;
        }
    }

    /// The plugins that run but keep failing, with what fails.
    #[must_use]
    pub fn failing_plugins(&self) -> Vec<(String, String)> {
        self.failing.lock().map(|f| f.clone()).unwrap_or_default()
    }

    pub(crate) fn set_critical(&self, plugins: &BTreeMap<crate::plugin::PluginId, String>) {
        if let Ok(mut c) = self.critical.lock() {
            *c = plugins
                .iter()
                .map(|(id, why)| (id.to_string(), why.clone()))
                .collect();
        }
    }

    /// The plugins that nothing turns off, with what makes each one so.
    #[must_use]
    pub fn critical_plugins(&self) -> Vec<(String, String)> {
        self.critical.lock().map(|c| c.clone()).unwrap_or_default()
    }

    /// The plugins turned off while running, with the reason.
    #[must_use]
    pub fn disabled_plugins(&self) -> Vec<(String, String)> {
        self.disabled
            .try_lock()
            .map(|d| d.clone())
            .unwrap_or_default()
    }
}
