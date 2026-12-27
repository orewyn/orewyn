//! The `[plugin-reload]` table: what starts a reload and what it may cost
//! ([ADR-0061](../../../docs/adr/ADR-0061-the-reload-trigger-and-reload-sets.md)).

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::plugins::bad;
use crate::config::settings::ConfigError;

/// The `[plugin-reload]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct ReloadFile {
    /// Look for changed plugin files and config toggles while the instance runs.
    pub enabled: bool,
    /// Milliseconds between two looks at the plugin directory and the config file.
    pub poll_ms: u64,
    /// Changes that are seen within this many milliseconds of each other make one reload.
    pub debounce_ms: u64,
    /// Milliseconds that the save, migrate and restore steps of one reload may take.
    pub budget_ms: u64,
    /// Ticks between two saves of each plugin copy, for the restore after a trap.
    pub save_interval_ticks: u64,
    /// Most MiB that one copy's save hook may return.
    pub state_max_mib: u32,
}

impl Default for ReloadFile {
    fn default() -> Self {
        Self {
            enabled: true,
            poll_ms: 1000,
            debounce_ms: 500,
            budget_ms: 25,
            save_interval_ticks: 100,
            state_max_mib: 16,
        }
    }
}

/// The reload settings, checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReloadSettings {
    /// Whether files and the config are polled.
    pub enabled: bool,
    /// Time between two polls.
    pub poll: Duration,
    /// Quiet time that closes a reload set.
    pub debounce: Duration,
    /// Time for step 4 of a reload.
    pub budget: Duration,
    /// Ticks between two periodic saves.
    pub save_interval_ticks: u64,
    /// Most bytes that one copy may save.
    pub state_max_bytes: usize,
}

impl Default for ReloadSettings {
    fn default() -> Self {
        // The defaults are valid; a test checks it.
        settings(&ReloadFile::default()).unwrap_or(Self {
            enabled: true,
            poll: Duration::from_secs(1),
            debounce: Duration::from_millis(500),
            budget: Duration::from_millis(25),
            save_interval_ticks: 100,
            state_max_bytes: 16 << 20,
        })
    }
}

pub(crate) fn settings(f: &ReloadFile) -> Result<ReloadSettings, ConfigError> {
    if f.budget_ms == 0 || f.budget_ms >= 50 {
        return Err(bad(
            "plugin-reload.budget-ms",
            "must be at least 1 and under 50, one tick",
        ));
    }
    if f.save_interval_ticks == 0 {
        return Err(bad(
            "plugin-reload.save-interval-ticks",
            "must be at least 1",
        ));
    }
    if f.poll_ms == 0 {
        return Err(bad("plugin-reload.poll-ms", "must be at least 1"));
    }
    if f.state_max_mib == 0 {
        return Err(bad("plugin-reload.state-max-mib", "must be at least 1"));
    }
    Ok(ReloadSettings {
        enabled: f.enabled,
        poll: Duration::from_millis(f.poll_ms),
        debounce: Duration::from_millis(f.debounce_ms),
        budget: Duration::from_millis(f.budget_ms),
        save_interval_ticks: f.save_interval_ticks,
        state_max_bytes: usize::try_from(f.state_max_mib).unwrap_or(16) << 20,
    })
}
