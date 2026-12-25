//! The `[regions]` and `[tick]` tables: how a world splits into regions and
//! how many workers tick them
//! ([ADR 0065](../../docs/adr/0065-region-merge-split-and-keys.md)).

use serde::{Deserialize, Serialize};

use crate::config::settings::ConfigError;

/// The `[regions]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct RegionsFile {
    /// Sections apart under which two regions merge. At least 1.
    pub merge_buffer_sections: u32,
    /// Ticks that a gap must last before a region splits.
    pub split_delay_ticks: u64,
    /// Chunks around a player that keep sections active.
    pub simulation_distance_chunks: u32,
}

impl Default for RegionsFile {
    fn default() -> Self {
        Self {
            merge_buffer_sections: 1,
            split_delay_ticks: 600,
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
    /// Most rounds of queued contract calls in one tick.
    pub max_call_rounds: u32,
    /// Random ticks in each chunk section in each tick, vanilla's `random_tick_speed`.
    pub random_tick_speed: u32,
}

impl Default for TickFile {
    fn default() -> Self {
        Self {
            workers: 0,
            generation_threads: 0,
            max_call_rounds: 8,
            random_tick_speed: 3,
        }
    }
}

/// The region and tick settings, checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionSettings {
    /// See [`RegionsFile::merge_buffer_sections`].
    pub merge_buffer_sections: u32,
    /// See [`RegionsFile::split_delay_ticks`].
    pub split_delay_ticks: u64,
    /// See [`RegionsFile::simulation_distance_chunks`].
    pub simulation_distance_chunks: u32,
    /// See [`TickFile::workers`].
    pub workers: u32,
    /// See [`TickFile::generation_threads`].
    pub generation_threads: u32,
    /// See [`TickFile::max_call_rounds`].
    pub max_call_rounds: u32,
    /// See [`TickFile::random_tick_speed`].
    pub random_tick_speed: u32,
}

impl Default for RegionSettings {
    fn default() -> Self {
        Self {
            merge_buffer_sections: 1,
            split_delay_ticks: 600,
            simulation_distance_chunks: 10,
            workers: 0,
            generation_threads: 0,
            max_call_rounds: 8,
            random_tick_speed: 3,
        }
    }
}

pub(crate) fn settings(r: &RegionsFile, t: &TickFile) -> Result<RegionSettings, ConfigError> {
    let bad = |key: &'static str, reason: &str| ConfigError::Value {
        key,
        reason: reason.to_owned(),
    };
    if r.merge_buffer_sections == 0 {
        return Err(bad(
            "regions.merge-buffer-sections",
            "must be at least 1: regions that touch must be one region",
        ));
    }
    if r.merge_buffer_sections > 64 {
        return Err(bad("regions.merge-buffer-sections", "must be at most 64"));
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
    if t.max_call_rounds == 0 {
        return Err(bad("tick.max-call-rounds", "must be at least 1"));
    }
    if t.random_tick_speed > 4096 {
        return Err(bad("tick.random-tick-speed", "must be at most 4096"));
    }
    Ok(RegionSettings {
        merge_buffer_sections: r.merge_buffer_sections,
        split_delay_ticks: r.split_delay_ticks,
        simulation_distance_chunks: r.simulation_distance_chunks,
        workers: t.workers,
        generation_threads: t.generation_threads,
        max_call_rounds: t.max_call_rounds,
        random_tick_speed: t.random_tick_speed,
    })
}
