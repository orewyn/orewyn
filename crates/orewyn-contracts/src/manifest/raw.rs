//! A manifest as its TOML states it, before it is checked.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use super::subscription::RawEvents;
use super::{
    BlockHook, CallLimits, ComponentDef, DatabaseRequest, ItemClaim, NamedPermission, Permissions,
    Query, Role, spawns,
};
use crate::plugin::band::Band;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Raw {
    pub(super) id: String,
    pub(super) version: String,
    #[serde(default = "default_roles")]
    pub(super) roles: Vec<Role>,
    #[serde(default)]
    pub(super) requires: BTreeMap<String, String>,
    #[serde(default)]
    pub(super) optional: BTreeMap<String, String>,
    #[serde(default)]
    pub(super) provides: BTreeMap<String, String>,
    /// Gone: accepted and ignored, with a warning when the plugin loads.
    #[serde(default)]
    pub(super) kind: Option<toml::Value>,
    /// Gone: only refused, with a message that says why.
    #[serde(default)]
    pub(super) scaling: Option<toml::Value>,
    #[serde(default)]
    pub(super) permissions: Permissions,
    #[serde(default)]
    pub(super) database: DatabaseRequest,
    #[serde(default)]
    pub(super) limits: CallLimits,
    #[serde(default)]
    pub(super) queries: BTreeMap<String, Query>,
    #[serde(default)]
    pub(super) events: RawEvents,
    #[serde(default)]
    pub(super) components: BTreeMap<String, ComponentDef>,
    #[serde(default, rename = "dropped-components")]
    pub(super) dropped: Vec<String>,
    #[serde(default)]
    pub(super) band: Band,
    #[serde(default, rename = "named-permissions")]
    pub(super) named_permissions: BTreeMap<String, NamedPermission>,
    #[serde(default, rename = "named-permission-patterns")]
    pub(super) patterns: BTreeMap<String, NamedPermission>,
    #[serde(default)]
    pub(super) files: BTreeMap<String, String>,
    #[serde(default)]
    pub(super) cookies: Vec<String>,
    #[serde(default)]
    pub(super) spawns: BTreeMap<String, spawns::RawSpawns>,
    #[serde(default)]
    pub(super) blocks: BTreeMap<String, BTreeSet<BlockHook>>,
    #[serde(default, rename = "weather-ticks")]
    pub(super) weather_ticks: bool,
    #[serde(default)]
    pub(super) minecarts: bool,
    #[serde(default)]
    pub(super) items: BTreeMap<String, ItemClaim>,
    #[serde(default)]
    pub(super) crafting: BTreeSet<String>,
}

fn default_roles() -> Vec<Role> {
    vec![Role::Game]
}
