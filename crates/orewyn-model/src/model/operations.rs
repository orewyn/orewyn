//! What plugins read about backups, pregeneration and the profiler
//! ([ADR-3417](../../../../docs/adr/ADR-3417-plugins-operate-the-instance-through-published-state.md)).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// The three as they stood when the tick began.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operations {
    /// The backups.
    pub backups: Backups,
    /// The worlds that keep what they generate, sorted: only they can be pre-generated.
    pub savable: Vec<String>,
    /// The pre-generation runs, sorted by world.
    pub runs: Vec<RunProgress>,
    /// Whether the profiler runs.
    pub profiling: bool,
    /// The report of the last profiler run that ended.
    pub profile: Option<Arc<Profile>>,
}

/// The backups of the instance.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backups {
    /// Whether the instance makes backups.
    pub available: bool,
    /// Whether one is asked for or runs.
    pub running: bool,
    /// How many have ended since the start, well or not.
    pub ended: u64,
    /// How the last one ended: its name, or why it failed.
    pub last: Option<Result<String, String>>,
    /// The complete backups, the oldest first.
    pub names: Arc<[String]>,
}

/// How far the run of one world is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunProgress {
    /// The ID of the world.
    pub world: String,
    /// The chunks that are done.
    pub done: u64,
    /// The chunks of the area.
    pub total: u64,
    /// The chunks that could not be loaded or generated.
    pub missing: u64,
    /// Whether it is paused.
    pub paused: bool,
}

/// What the plugins cost in one run of the profiler.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// The ticks that the run lasted.
    pub ticks: u64,
    /// One row for each plugin, the one that took the most time first.
    pub rows: Vec<ProfileRow>,
}

/// What one plugin cost.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileRow {
    /// Its ID.
    pub plugin: String,
    /// The time of all its calls, in microseconds.
    pub total_micros: u64,
    /// The time of its longest call, in microseconds.
    pub longest_micros: u64,
    /// How many calls.
    pub calls: u64,
    /// The bytes its copies hold at the end.
    pub memory_bytes: u64,
    /// Its traps in the run.
    pub traps: u32,
}
