//! What the kernel says about the running instance, for plugins to read
//! ([ADR-0380](../../../../docs/adr/ADR-0380-facts-about-the-running-instance.md)).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The plugins that run, as the two texts that plugins read.
#[derive(Debug, Default)]
struct Running {
    ids: String,
    versions: String,
}

/// The facts that change while the instance runs. The kernel writes them
/// before it runs a tick's plugins, so they are stable within a tick.
#[derive(Debug, Default)]
pub struct InstanceFacts {
    tick_micros: AtomicU32,
    max_players: AtomicU32,
    plugins: Mutex<Running>,
}

impl InstanceFacts {
    /// The average time the last ticks took, in microseconds.
    #[must_use]
    pub fn tick_micros(&self) -> u32 {
        self.tick_micros.load(Ordering::Relaxed)
    }

    /// The player limit.
    #[must_use]
    pub fn max_players(&self) -> u32 {
        self.max_players.load(Ordering::Relaxed)
    }

    /// The plugins that run, sorted, one ID on each line.
    #[must_use]
    pub fn plugins(&self) -> String {
        self.running().ids.clone()
    }

    /// The plugins that run with their versions, sorted, `id version` on each line.
    #[must_use]
    pub fn plugin_versions(&self) -> String {
        self.running().versions.clone()
    }

    fn running(&self) -> MutexGuard<'_, Running> {
        self.plugins.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sets what the next tick's plugins read.
    pub fn set_tick(&self, tick_micros: u32, max_players: u32) {
        self.tick_micros.store(tick_micros, Ordering::Relaxed);
        self.max_players.store(max_players, Ordering::Relaxed);
    }

    /// Sets the plugins that run: ID to version.
    pub fn set_plugins(&self, plugins: &BTreeMap<String, String>) {
        let ids: Vec<&str> = plugins.keys().map(String::as_str).collect();
        let lines: Vec<String> = plugins.iter().map(|(i, v)| format!("{i} {v}")).collect();
        *self.running() = Running {
            ids: ids.join("\n"),
            versions: lines.join("\n"),
        };
    }
}
