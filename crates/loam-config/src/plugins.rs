//! The `[plugins]` and `[plugin-limits]` tables.
//!
//! A plugin key is `true` or `false`, or a table with `enabled` and
//! `permissions.approved`. TOML cannot hold `"a:b" = true` and
//! `[plugins."a:b".permissions]` together, so the table form carries both
//! ([ADR 0027](../../docs/adr/0027-plugin-config-tables.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::settings::ConfigError;

/// The `[plugins]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginsFile {
    /// Directory with the plugin packages.
    pub dir: String,
    /// One entry for each plugin ID.
    #[serde(flatten)]
    pub entries: BTreeMap<String, PluginEntry>,
}

impl Default for PluginsFile {
    fn default() -> Self {
        Self {
            dir: "plugins".to_owned(),
            entries: BTreeMap::new(),
        }
    }
}

/// A plugin key: a toggle, or a table with the toggle and the approvals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PluginEntry {
    /// `"a:b" = true`.
    Toggle(bool),
    /// `[plugins."a:b"]`.
    Table(PluginTable),
}

/// The table form of a plugin key.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct PluginTable {
    /// The toggle. Missing means the plugin follows its parent.
    pub enabled: Option<bool>,
    /// What the admin approves for this plugin.
    pub permissions: ApprovedFile,
}

/// `permissions.approved`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ApprovedFile {
    /// The approved permissions, such as `host:players/read`.
    pub approved: Vec<String>,
}

/// The `[plugin-limits]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct LimitsFile {
    /// A call over this logs an overrun.
    pub soft_deadline_ms: u64,
    /// A call over this traps.
    pub hard_deadline_ms: u64,
    /// Memory for each plugin copy.
    pub memory_mib: u32,
    /// Traps before the plugin is disabled.
    pub traps_before_disable: u32,
}

impl Default for LimitsFile {
    fn default() -> Self {
        Self {
            soft_deadline_ms: 5,
            hard_deadline_ms: 20,
            memory_mib: 64,
            traps_before_disable: 3,
        }
    }
}

/// The plugin settings, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSettings {
    /// Directory with the plugin packages.
    pub dir: PathBuf,
    /// The toggle of each plugin ID that has one.
    pub toggles: BTreeMap<String, bool>,
    /// The approved permissions of each plugin ID.
    pub approved: BTreeMap<String, BTreeSet<String>>,
}

/// Time and memory limits for plugin calls, checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginLimits {
    /// A call over this logs an overrun and continues.
    pub soft_deadline: Duration,
    /// A call over this traps.
    pub hard_deadline: Duration,
    /// Memory for each plugin copy, in MiB.
    pub memory_mib: u32,
    /// Traps before the plugin is disabled.
    pub traps_before_disable: u32,
}

/// Half a tick at 20 TPS: the hard deadline stays under it.
const HALF_TICK_MS: u64 = 25;

fn bad(key: &'static str, reason: &str) -> ConfigError {
    ConfigError::Value {
        key,
        reason: reason.to_owned(),
    }
}

pub(crate) fn settings(f: PluginsFile) -> PluginSettings {
    let mut toggles = BTreeMap::new();
    let mut approved = BTreeMap::new();
    for (id, entry) in f.entries {
        match entry {
            PluginEntry::Toggle(on) => {
                toggles.insert(id, on);
            }
            PluginEntry::Table(t) => {
                if let Some(on) = t.enabled {
                    toggles.insert(id.clone(), on);
                }
                approved.insert(id, t.permissions.approved.into_iter().collect());
            }
        }
    }
    PluginSettings {
        dir: PathBuf::from(f.dir),
        toggles,
        approved,
    }
}

pub(crate) fn limits(f: &LimitsFile) -> Result<PluginLimits, ConfigError> {
    if f.hard_deadline_ms >= HALF_TICK_MS || f.hard_deadline_ms == 0 {
        return Err(bad(
            "plugin-limits.hard-deadline-ms",
            "must be at least 1 and under 25 (half a tick)",
        ));
    }
    if f.soft_deadline_ms == 0 || f.soft_deadline_ms >= f.hard_deadline_ms {
        return Err(bad(
            "plugin-limits.soft-deadline-ms",
            "must be at least 1 and less than the hard deadline",
        ));
    }
    if f.memory_mib == 0 || f.memory_mib > 4096 {
        return Err(bad("plugin-limits.memory-mib", "must be 1 to 4096"));
    }
    if f.traps_before_disable == 0 {
        return Err(bad(
            "plugin-limits.traps-before-disable",
            "must be at least 1",
        ));
    }
    Ok(PluginLimits {
        soft_deadline: Duration::from_millis(f.soft_deadline_ms),
        hard_deadline: Duration::from_millis(f.hard_deadline_ms),
        memory_mib: f.memory_mib,
        traps_before_disable: f.traps_before_disable,
    })
}
