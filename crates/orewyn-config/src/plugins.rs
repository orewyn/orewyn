//! The `[plugins]` and `[plugin-limits]` tables.
//!
//! A plugin key is `true` or `false`, or a table with `enabled`,
//! `permissions.approved` and more. TOML cannot hold `"a:b" = true` and
//! `[plugins."a:b".permissions]` together, so the table form carries both
//! ([ADR-0025](../../../docs/adr/ADR-0025-plugin-config-tables.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::cluster::InstanceMode;
use crate::config::log::LogLevel;
use crate::config::settings::{ConfigError, value};

/// The value of a key that is gone. Only that the file has it counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "serde::de::IgnoredAny")]
pub struct Gone;

impl From<serde::de::IgnoredAny> for Gone {
    fn from(_: serde::de::IgnoredAny) -> Self {
        Self
    }
}

/// The `[plugins]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginsFile {
    /// Directory with the plugin packages.
    pub dir: String,
    /// Directory for the precompiled plugin cache.
    #[serde(rename = "cache-dir")]
    pub cache_dir: String,
    /// Approve every permission that a plugin asks for.
    #[serde(rename = "approve-all-permissions")]
    pub approve_all_permissions: bool,
    /// Threads that run the plugins; 0 is as many as there are cores.
    pub threads: usize,
    /// Gone: only refused, with a message that says why.
    #[serde(skip_serializing)]
    pub preset: Option<Gone>,
    /// One entry for each plugin ID.
    #[serde(flatten)]
    pub entries: BTreeMap<String, PluginEntry>,
}

impl Default for PluginsFile {
    fn default() -> Self {
        Self {
            dir: "plugins".to_owned(),
            cache_dir: "cache/plugins".to_owned(),
            approve_all_permissions: false,
            threads: 0,
            preset: None,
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
    Table(Box<PluginTable>),
}

/// The table form of a plugin key.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct PluginTable {
    /// The toggle. Missing means the plugin follows its parent.
    pub enabled: Option<bool>,
    /// What the admin approves for this plugin.
    pub permissions: ApprovedFile,
    /// Give the plugin the higher call limits that its manifest asks for.
    #[serde(rename = "raise-limits")]
    pub raise_limits: bool,
    /// Gone: only refused, with a message that says why.
    #[serde(skip_serializing)]
    pub scope: Option<Gone>,
    /// Gone: only refused, with a message that says why.
    #[serde(skip_serializing)]
    pub worlds: Option<Gone>,
    /// `admin`, `protection`, `gameplay` or `cosmetic`: moves the plugin to another band.
    /// Missing keeps the band of the manifest.
    pub band: Option<String>,
    /// The level of the plugin's own log lines, in place of `log.level`.
    /// Missing follows the parent ID.
    #[serde(rename = "log-level", skip_serializing_if = "Option::is_none")]
    pub log_level: Option<String>,
    /// `[plugins."<id>".database]`: where its tables live, in place of what
    /// its manifest asks for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub database: Option<crate::config::database::NamespaceFile>,
}

/// `permissions.approved` and where the plugin may send requests.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ApprovedFile {
    /// The approved permissions, such as `host:players/read`.
    pub approved: Vec<String>,
    /// Where `host:http/send` may go: `host` for the port of the scheme, or
    /// `host:port`. Only public addresses.
    pub hosts: Vec<String>,
    /// As `hosts`, for a service in a private network or on this machine.
    #[serde(rename = "private-hosts")]
    pub private_hosts: Vec<String>,
}

/// The plugin settings, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSettings {
    /// `mode`: only the plugins that list the role it gives load.
    pub mode: InstanceMode,
    /// Directory with the plugin packages.
    pub dir: PathBuf,
    /// Directory for the precompiled plugin cache.
    pub cache_dir: PathBuf,
    /// Every permission that a plugin asks for counts as approved.
    pub approve_all: bool,
    /// Threads that run the plugins; 0 is as many as there are cores.
    pub threads: usize,
    /// The toggle of each plugin ID that has one.
    pub toggles: BTreeMap<String, bool>,
    /// The approved permissions of each plugin ID.
    pub approved: BTreeMap<String, BTreeSet<String>>,
    /// Where each plugin ID may send requests.
    pub hosts: BTreeMap<String, Hosts>,
    /// The plugin IDs that may have the call limits that their manifest asks for.
    pub raised: BTreeSet<String>,
    /// The band of each plugin ID that the config moves.
    pub bands: BTreeMap<String, String>,
    /// The log level of each plugin ID that has one.
    pub log_levels: BTreeMap<String, LogLevel>,
    /// The `database` table of each plugin ID that has one.
    pub namespaces: BTreeMap<String, crate::config::database::NamespaceFile>,
}

/// The hosts that a plugin may send requests to, in lower case.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hosts {
    /// Reached at public addresses only.
    pub public: BTreeSet<String>,
    /// Reached at any address.
    pub private: BTreeSet<String>,
}

impl Hosts {
    fn of(f: &ApprovedFile) -> Self {
        let lower = |l: &[String]| l.iter().map(|h| h.to_ascii_lowercase()).collect();
        Self {
            public: lower(&f.hosts),
            private: lower(&f.private_hosts),
        }
    }
}

/// Why a config that still has a key that limits a plugin to part of an instance is refused.
pub(crate) const RUNS_ONCE: &str = "the plugin now runs once, so delete this key";

/// The switch of the crafting stations and vanilla's recipes, which left the instance.
const CRAFTING: &str = "vanilla:crafting";

/// Above any number of cores, and it bounds the threads that a typo starts.
const MAX_THREADS: usize = 256;

fn threads(n: usize) -> Result<usize, ConfigError> {
    (n <= MAX_THREADS)
        .then_some(n)
        .ok_or_else(|| value("plugins.threads", "must be 0 to 256"))
}

pub(crate) fn settings(f: PluginsFile, mode: InstanceMode) -> Result<PluginSettings, ConfigError> {
    if f.preset.is_some() {
        return Err(value("plugins.preset", RUNS_ONCE));
    }
    if f.entries.contains_key(CRAFTING) {
        return Err(value(
            "plugins.\"vanilla:crafting\"",
            "Orewyn holds no crafting stations or vanilla recipes: install the plugin \
             `fallow:crafting` for them, and delete this key",
        ));
    }
    let mut out = PluginSettings {
        mode,
        dir: PathBuf::from(f.dir),
        cache_dir: PathBuf::from(f.cache_dir),
        approve_all: f.approve_all_permissions,
        threads: 0,
        toggles: BTreeMap::new(),
        approved: BTreeMap::new(),
        hosts: BTreeMap::new(),
        raised: BTreeSet::new(),
        bands: BTreeMap::new(),
        log_levels: BTreeMap::new(),
        namespaces: BTreeMap::new(),
    };
    for (id, entry) in f.entries {
        match entry {
            PluginEntry::Toggle(on) => {
                out.toggles.insert(id, on);
            }
            PluginEntry::Table(t) => table(&mut out, id, *t)?,
        }
    }
    out.threads = threads(f.threads)?;
    Ok(out)
}

/// Adds what the table of the plugin `id` says.
fn table(out: &mut PluginSettings, id: String, t: PluginTable) -> Result<(), ConfigError> {
    if let Some(on) = t.enabled {
        out.toggles.insert(id.clone(), on);
    }
    if t.scope.is_some() {
        return Err(value("plugins.<id>.scope", RUNS_ONCE));
    }
    if t.worlds.is_some() {
        return Err(value("plugins.<id>.worlds", RUNS_ONCE));
    }
    if let Some(band) = t.band {
        out.bands.insert(id.clone(), band);
    }
    if let Some(level) = t.log_level {
        let level = LogLevel::parse("plugins.<id>.log-level", &level)?;
        out.log_levels.insert(id.clone(), level);
    }
    if let Some(tables) = t.database {
        out.namespaces.insert(id.clone(), tables);
    }
    if t.raise_limits {
        out.raised.insert(id.clone());
    }
    out.hosts.insert(id.clone(), Hosts::of(&t.permissions));
    out.approved
        .insert(id, t.permissions.approved.into_iter().collect());
    Ok(())
}
