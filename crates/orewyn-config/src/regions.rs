//! The `[regions]` and `[tick]` tables: how far around a player a world is active and
//! how many workers tick it
//! ([ADR-0572](../../../docs/adr/ADR-0572-the-kernel-keeps-active-sections-not-regions.md)).

use serde::{Deserialize, Serialize};

use crate::config::settings::ConfigError;

const NO_REGIONS: &str = "a world has no regions any more: remove the key";

/// The `[regions]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct RegionsFile {
    /// Gone with regions: only refused.
    #[serde(skip_serializing)]
    pub merge_buffer_sections: Option<crate::config::Gone>,
    /// Gone with regions: only refused.
    #[serde(skip_serializing)]
    pub split_delay_ticks: Option<crate::config::Gone>,
    /// Chunks around a player that keep sections active.
    pub simulation_distance_chunks: u32,
}

impl Default for RegionsFile {
    fn default() -> Self {
        Self {
            merge_buffer_sections: None,
            split_delay_ticks: None,
            simulation_distance_chunks: 10,
        }
    }
}

/// The `[tick]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct TickFile {
    /// Threads that tick regions and plugins. 0 is the number of cores; 1
    /// runs everything on the tick thread with no pool.
    pub workers: u32,
    /// Threads beside the tick that generate and light chunks. 0 is as many as the workers.
    pub generation_threads: u32,
    /// Gone with region scope: only refused.
    #[serde(skip_serializing)]
    pub max_call_rounds: Option<crate::config::Gone>,
    /// Random ticks in each chunk section in each tick, vanilla's `random_tick_speed`.
    pub random_tick_speed: u32,
}

impl Default for TickFile {
    fn default() -> Self {
        Self {
            workers: 0,
            generation_threads: 0,
            max_call_rounds: None,
            random_tick_speed: 3,
        }
    }
}

/// The region and tick settings, checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionSettings {
    /// See [`RegionsFile::simulation_distance_chunks`].
    pub simulation_distance_chunks: u32,
    /// See [`TickFile::workers`].
    pub workers: u32,
    /// See [`TickFile::generation_threads`].
    pub generation_threads: u32,
    /// See [`TickFile::random_tick_speed`].
    pub random_tick_speed: u32,
    /// Hands every paced phase to the workers, however small. No config key sets it: a test
    /// does, so that a few mobs prove that the workers change no result.
    pub share_small_phases: bool,
    /// Runs no tick until the test harness lets the players in. No config key sets it.
    pub held_start: bool,
}

impl Default for RegionSettings {
    fn default() -> Self {
        Self {
            simulation_distance_chunks: 10,
            workers: 0,
            generation_threads: 0,
            random_tick_speed: 3,
            share_small_phases: false,
            held_start: false,
        }
    }
}

pub(crate) fn settings(r: &RegionsFile, t: &TickFile) -> Result<RegionSettings, ConfigError> {
    let bad = |key: &'static str, reason: &str| ConfigError::Value {
        key,
        reason: reason.to_owned(),
    };
    for (key, there) in [
        (
            "regions.merge-buffer-sections",
            r.merge_buffer_sections.is_some(),
        ),
        ("regions.split-delay-ticks", r.split_delay_ticks.is_some()),
    ] {
        if there {
            return Err(bad(key, NO_REGIONS));
        }
    }
    if r.simulation_distance_chunks == 0 || r.simulation_distance_chunks > 64 {
        return Err(bad(
            "regions.simulation-distance-chunks",
            "must be between 1 and 64",
        ));
    }
    if t.workers > 256 {
        return Err(bad("tick.workers", "must be at most 256"));
    }
    if t.generation_threads > 256 {
        return Err(bad("tick.generation-threads", "must be at most 256"));
    }
    if t.max_call_rounds.is_some() {
        return Err(bad(
            "tick.max-call-rounds",
            crate::config::plugins::RUNS_ONCE,
        ));
    }
    if t.random_tick_speed > 4096 {
        return Err(bad("tick.random-tick-speed", "must be at most 4096"));
    }
    Ok(RegionSettings {
        simulation_distance_chunks: r.simulation_distance_chunks,
        workers: t.workers,
        generation_threads: t.generation_threads,
        random_tick_speed: t.random_tick_speed,
        share_small_phases: false,
        held_start: false,
    })
}
