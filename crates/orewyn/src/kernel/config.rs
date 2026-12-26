//! The settings of the kernel.

use std::time::Duration;

use crate::plugin::Parts;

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
    /// Sections under which regions merge.
    pub merge_buffer: u32,
    /// Ticks that a gap lasts before its region splits.
    pub split_delay: u64,
    /// Chunks around a player that keep sections active.
    pub simulation_distance: u32,
    /// Random ticks in each chunk section in each tick, vanilla's `random_tick_speed`.
    pub random_tick_speed: u32,
    /// Threads of the pool; 0 is the number of cores.
    pub workers: usize,
    /// Threads beside the ticks that generate and light chunks; 0 is as many as the workers.
    pub generation_threads: usize,
    /// Most rounds of queued contract calls in one tick.
    pub max_call_rounds: u32,
    /// Time for step 4 of a reload; `None` for no limit, as in a replay.
    pub reload_budget: Option<Duration>,
    /// Ticks between two saves of each plugin copy; 0 for never.
    pub save_interval: u64,
    /// The parts of vanilla survival that are on.
    pub parts: Parts,
}

impl Default for KernelConfig {
    fn default() -> Self {
        Self {
            tick: Duration::from_millis(50),
            status_batch: 256,
            traps_before_disable: 3,
            max_copies: 256,
            merge_buffer: 1,
            split_delay: 600,
            simulation_distance: 2,
            random_tick_speed: 3,
            workers: 1,
            generation_threads: 0,
            max_call_rounds: 8,
            reload_budget: Some(Duration::from_millis(25)),
            save_interval: 100,
            parts: Parts::default(),
        }
    }
}
