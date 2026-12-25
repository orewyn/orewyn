//! The `[plugins]` and `[plugin-limits]` tables.
//!
//! A plugin key is `true` or `false`, or a table with `enabled`,
//! `permissions.approved` and more. TOML cannot hold `"a:b" = true` and
//! `[plugins."a:b".permissions]` together, so the table form carries both
//! ([ADR 0027](../../docs/adr/0027-plugin-config-tables.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::cluster::InstanceMode;
use crate::config::log::LogLevel;
use crate::config::settings::ConfigError;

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
    /// A preset: `performance` puts every first-party plugin that declares
    /// `region` in `[scaling] safe` at region scope. A `scope` set for a plugin wins.
    pub preset: String,
    /// One entry for each plugin ID.
    #[serde(flatten)]
    pub entries: BTreeMap<String, PluginEntry>,
}

impl Default for PluginsFile {
    fn default() -> Self {
        Self {
            dir: "plugins".to_owned(),
            cache_dir: "cache/plugins".to_owned(),
            approve_all_permissions: true,
            preset: String::new(),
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
    /// `instance` (default), `world` or `region`. Missing follows the parent ID.
    pub scope: Option<String>,
    /// The worlds where the plugin runs; an entry can end with `*`. Missing
    /// follows the parent ID.
    pub worlds: Option<Vec<String>>,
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
    /// Whether `mode` makes this instance a proxy: only the plugins of the role
    /// `proxy` load there, and those of the role `game` everywhere else.
    pub proxy: bool,
    /// Directory with the plugin packages.
    pub dir: PathBuf,
    /// Directory for the precompiled plugin cache.
    pub cache_dir: PathBuf,
    /// Every permission that a plugin asks for counts as approved.
    pub approve_all: bool,
    /// The toggle of each plugin ID that has one.
    pub toggles: BTreeMap<String, bool>,
    /// The approved permissions of each plugin ID.
    pub approved: BTreeMap<String, BTreeSet<String>>,
    /// Where each plugin ID may send requests.
    pub hosts: BTreeMap<String, Hosts>,
    /// The plugin IDs that may have the call limits that their manifest asks for.
    pub raised: BTreeSet<String>,
    /// The scope of each plugin ID that has one: `instance`, `world` or `region`.
    pub scopes: BTreeMap<String, String>,
    /// The `worlds` list of each plugin ID that has one.
    pub worlds: BTreeMap<String, Vec<String>>,
    /// The band of each plugin ID that the config moves.
    pub bands: BTreeMap<String, String>,
    /// The log level of each plugin ID that has one.
    pub log_levels: BTreeMap<String, LogLevel>,
    /// The preset that picks scopes for plugins with no `scope` of their own.
    pub preset: Preset,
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

/// `[plugins] preset`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Preset {
    /// No preset: every plugin is at instance scope unless the config says otherwise.
    #[default]
    None,
    /// First-party plugins that declare region-safe run at region scope.
    Performance,
}

pub(crate) fn bad(key: &'static str, reason: &str) -> ConfigError {
    ConfigError::Value {
        key,
        reason: reason.to_owned(),
    }
}

pub(crate) fn settings(f: PluginsFile, mode: InstanceMode) -> Result<PluginSettings, ConfigError> {
    let preset = match f.preset.as_str() {
        "" => Preset::None,
        "performance" => Preset::Performance,
        other => {
            return Err(bad(
                "plugins.preset",
                &format!("`{other}` is not a preset; the only preset is `performance`"),
            ));
        }
    };
    let mut toggles = BTreeMap::new();
    let mut approved = BTreeMap::new();
    let mut raised = BTreeSet::new();
    let mut hosts = BTreeMap::new();
    let mut scopes = BTreeMap::new();
    let mut worlds = BTreeMap::new();
    let mut bands = BTreeMap::new();
    let mut namespaces = BTreeMap::new();
    let mut log_levels = BTreeMap::new();
    for (id, entry) in f.entries {
        match entry {
            PluginEntry::Toggle(on) => {
                toggles.insert(id, on);
            }
            PluginEntry::Table(t) => {
                if let Some(on) = t.enabled {
                    toggles.insert(id.clone(), on);
                }
                if let Some(scope) = t.scope {
                    scopes.insert(id.clone(), scope);
                }
                if let Some(band) = t.band {
                    bands.insert(id.clone(), band);
                }
                if let Some(level) = t.log_level {
                    let level = LogLevel::parse("plugins.<id>.log-level", &level)?;
                    log_levels.insert(id.clone(), level);
                }
                if let Some(list) = t.worlds {
                    worlds.insert(id.clone(), list);
                }
                if let Some(tables) = t.database {
                    namespaces.insert(id.clone(), tables);
                }
                if t.raise_limits {
                    raised.insert(id.clone());
                }
                hosts.insert(id.clone(), Hosts::of(&t.permissions));
                approved.insert(id, t.permissions.approved.into_iter().collect());
            }
        }
    }
    Ok(PluginSettings {
        proxy: mode == InstanceMode::Proxy,
        dir: PathBuf::from(f.dir),
        cache_dir: PathBuf::from(f.cache_dir),
        approve_all: f.approve_all_permissions,
        toggles,
        approved,
        hosts,
        raised,
        scopes,
        worlds,
        bands,
        preset,
        namespaces,
        log_levels,
    })
}
