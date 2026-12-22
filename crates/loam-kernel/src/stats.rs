//! What a test or an operator can read from the kernel thread.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::events::inspector::Inspector;

/// Most tick durations kept between two reads.
const MAX_TICK_SAMPLES: usize = 20_000;

/// What a test or an operator can read from outside the thread.
#[derive(Debug, Default)]
pub struct KernelStats {
    ticks: AtomicU64,
    players: AtomicU64,
    busy_ns: AtomicU64,
    tick_ns: Mutex<Vec<u64>>,
    disabled: Mutex<Vec<(String, String)>>,
    inspector: Mutex<Option<Arc<Inspector>>>,
    pace: crate::pace::Pace,
    stop: tokio::sync::Notify,
}

impl KernelStats {
    pub(crate) fn add_busy(&self, took: Duration) {
        let ns = u64::try_from(took.as_nanos()).unwrap_or(u64::MAX);
        self.busy_ns.fetch_add(ns, Ordering::Relaxed);
        if let Ok(mut t) = self.tick_ns.lock() {
            // One clock read for each tick; the list is bounded, and whoever
            // reads the stats empties it ([ADR 0062](../../docs/adr/0062-metrics-feature-and-counting-allocator.md)).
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

    /// Time the kernel thread has spent running ticks, for benchmarks.
    #[must_use]
    pub fn busy(&self) -> Duration {
        Duration::from_nanos(self.busy_ns.load(Ordering::Relaxed))
    }

    pub(crate) fn set_tick(&self, tick: u64) {
        self.ticks.store(tick, Ordering::Relaxed);
    }

    pub(crate) fn set_players(&self, players: usize) {
        let players = u64::try_from(players).unwrap_or(u64::MAX);
        self.players.store(players, Ordering::Relaxed);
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

    /// The controls of a test harness over the tick loop.
    #[must_use]
    pub const fn pace(&self) -> &crate::pace::Pace {
        &self.pace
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
