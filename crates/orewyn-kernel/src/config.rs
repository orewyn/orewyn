//! The settings of the kernel.

use std::time::Duration;

use orewyn_contracts::Parts;

/// Kernel settings.
#[derive(Debug, Clone, Copy)]
pub struct KernelConfig {
    /// Time between ticks. 50 ms is 20 TPS.
    pub tick: Duration,
    /// Most status requests decided in one tick.
    pub status_batch: usize,
    /// Threads that run plugins; 0 is the number of cores.
    pub plugin_threads: usize,
    /// How long the tick waits for a call in step; `None` runs plugins in step with the tick,
    /// which waits for every call, as the harness and replays do.
    pub call_deadline: Option<Duration>,
    /// Traps before a plugin is disabled.
    pub traps_before_pause: u32,
    /// Chunks around a player that keep sections active.
    pub simulation_distance: u32,
    /// Random ticks in each chunk section in each tick, vanilla's `random_tick_speed`.
    pub random_tick_speed: u32,
    /// Threads of the pool; 0 is the number of cores.
    pub workers: usize,
    /// Threads beside the ticks that generate and light chunks; 0 is as many as the workers.
    pub generation_threads: usize,
    /// Hands every paced phase to the workers, however small; for tests.
    pub share_small_phases: bool,
    /// Runs no tick until a harness lets the loop go ([`crate::kernel::pace::Pace`]).
    pub held_start: bool,
    /// Time for step 4 of a reload; `None` for no limit, as in a replay.
    pub reload_budget: Option<Duration>,
    /// Ticks between two saves of each plugin copy; 0 for never.
    pub save_interval: u64,
    /// The most bytes that the view which a plugin keeps may alone hold.
    pub view_memory: usize,
    /// The parts of vanilla survival that are on.
    pub parts: Parts,
}

impl Default for KernelConfig {
    fn default() -> Self {
        Self {
            tick: Duration::from_millis(50),
            status_batch: 256,
            plugin_threads: 0,
            call_deadline: None,
            traps_before_pause: 3,
            simulation_distance: 2,
            random_tick_speed: 3,
            workers: 1,
            generation_threads: 0,
            share_small_phases: false,
            held_start: false,
            reload_budget: Some(Duration::from_millis(25)),
            save_interval: 100,
            view_memory: 64 << 20,
            parts: Parts::default(),
        }
    }
}
