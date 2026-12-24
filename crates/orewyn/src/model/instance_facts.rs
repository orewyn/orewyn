//! What the kernel says about the running instance, for plugins to read
//! ([ADR i0536](../../../../docs/adr/i0536-facts-about-the-running-instance.md)).

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};

/// The facts that change while the instance runs. The kernel writes them
/// before it runs a tick's plugins, so they are stable within a tick.
#[derive(Debug, Default)]
pub struct InstanceFacts {
    tick_micros: AtomicU32,
    max_players: AtomicU32,
    /// The IDs of the plugins that run, one on each line.
    plugins: Mutex<String>,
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
        let plugins = self.plugins.lock();
        plugins.unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Sets what the next tick's plugins read.
    pub fn set_tick(&self, tick_micros: u32, max_players: u32) {
        self.tick_micros.store(tick_micros, Ordering::Relaxed);
        self.max_players.store(max_players, Ordering::Relaxed);
    }

    /// Sets the plugins that run.
    pub fn set_plugins(&self, plugins: String) {
        *self.plugins.lock().unwrap_or_else(PoisonError::into_inner) = plugins;
    }
}
