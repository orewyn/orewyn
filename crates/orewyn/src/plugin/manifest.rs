//! The manifest of one plugin.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::spawning::SpawnRule;
use semver::{Version, VersionReq};
use serde::Deserialize;

use crate::plugin::band::Band;
use crate::plugin::error::ManifestError;
use crate::plugin::events::{EventDef, build_event, host_events};
use crate::plugin::id::PluginId;

mod blocks;
mod check;
mod commands;
mod cookies;
mod kinds;
mod parts;
mod role;
mod spawns;
mod subscription;

pub use crate::model::is_identifier;
pub use blocks::BlockHook;
pub(crate) use commands::{CodeCommand, declare};
pub use commands::{CommandDecl, CommandSyntax};
pub use kinds::{ENGINE_CONTRACTS, Kinds};

pub use parts::{
    CallLimits, ComponentDef, DatabaseRequest, MAX_HARD_DEADLINE_MS, MAX_MEMORY_MIB, Permissions,
    Query, parse_version_loose,
};
pub use role::Role;
pub use subscription::EventSub;
use subscription::RawEvents;

/// Foundation or extension. A plugin has one or both ([`Kinds`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Implements an engine contract.
    Foundation,
    /// Adds game logic.
    Extension,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    id: String,
    version: String,
    kind: kinds::RawKinds,
    #[serde(default = "default_roles")]
    roles: Vec<Role>,
    #[serde(default)]
    requires: BTreeMap<String, String>,
    #[serde(default)]
    optional: BTreeMap<String, String>,
    #[serde(default)]
    provides: BTreeMap<String, String>,
    /// Gone: only refused, with a message that says why.
    #[serde(default)]
    scaling: Option<toml::Value>,
    #[serde(default)]
    permissions: Permissions,
    #[serde(default)]
    database: DatabaseRequest,
    #[serde(default)]
    limits: CallLimits,
    #[serde(default)]
    queries: BTreeMap<String, Query>,
    #[serde(default)]
    events: RawEvents,
    #[serde(default)]
    components: BTreeMap<String, ComponentDef>,
    #[serde(default, rename = "dropped-components")]
    dropped: Vec<String>,
    #[serde(default)]
    band: Band,
    #[serde(default, rename = "named-permissions")]
    named_permissions: BTreeMap<String, u8>,
    #[serde(default)]
    files: BTreeMap<String, String>,
    #[serde(default)]
    cookies: Vec<String>,
    #[serde(default)]
    spawns: BTreeMap<String, spawns::RawSpawns>,
    #[serde(default)]
    blocks: BTreeMap<String, BTreeSet<BlockHook>>,
}

fn default_roles() -> Vec<Role> {
    vec![Role::Game]
}

/// A checked manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// The plugin ID.
    pub id: PluginId,
    /// The plugin version.
    pub version: Version,
    /// Foundation, extension or both.
    pub kind: Kinds,
    /// Where it runs.
    pub roles: Vec<Role>,
    /// Contracts it needs. It does not load without them.
    pub requires: BTreeMap<String, VersionReq>,
    /// Contracts it uses if they are there.
    pub optional: BTreeMap<String, VersionReq>,
    /// Contracts it implements, with their versions.
    pub provides: BTreeMap<String, Version>,
    /// Permissions it asks for.
    pub permissions: Permissions,
    /// Where it asks for its database tables.
    pub database: DatabaseRequest,
    /// The higher call limits it asks for.
    pub limits: CallLimits,
    /// Static queries by name.
    pub queries: BTreeMap<String, Query>,
    /// Event subscriptions by event ID.
    pub events: BTreeMap<String, EventSub>,
    /// Events that the plugin defines, by event ID.
    pub defines: BTreeMap<String, EventDef>,
    /// The band of the plugin's decisions, before the config moves it.
    pub band: Band,
    /// Component types it defines, by component ID.
    pub components: BTreeMap<String, ComponentDef>,
    /// Component types that an earlier version defined and this one does not.
    pub dropped: Vec<String>,
    /// The commands that the plugin adds, by name.
    pub commands: BTreeMap<String, CommandDecl>,
    /// Its named permissions, each with the operator level it needs by default.
    pub named_permissions: BTreeMap<String, u8>,
    /// The files that the instance writes into the plugin's folder when they
    /// are missing, by relative path (`[plugin.files]`).
    pub files: BTreeMap<String, String>,
    /// The cookies that the plugin reads from a client at its login.
    pub cookies: Vec<String>,
    /// How its mobs appear by themselves (`[plugin.spawns.<type>]`).
    pub spawns: Vec<SpawnRule>,
    /// The hooks of vanilla blocks that it claims (`[plugin.blocks]`).
    pub blocks: BTreeMap<String, BTreeSet<BlockHook>>,
}

impl Manifest {
    /// Parses and checks one manifest in TOML.
    ///
    /// # Errors
    ///
    /// Fails with a reason that names the plugin where it can.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let raw: Raw = toml::from_str(text).map_err(|e| ManifestError::Toml(e.to_string()))?;
        let manifest = Self::from_raw(raw)?;
        check::run(&manifest)?;
        cookies::check(&manifest)?;
        Ok(manifest)
    }

    fn from_raw(raw: Raw) -> Result<Self, ManifestError> {
        let id: PluginId = raw.id.parse()?;
        let plugin = id.to_string();
        check::no_scaling(raw.scaling.as_ref(), &plugin)?;
        let bad = |key: &str, value: &str, e: &semver::Error| ManifestError::BadVersion {
            plugin: plugin.clone(),
            key: key.to_owned(),
            value: value.to_owned(),
            reason: e.to_string(),
        };
        let version =
            parse_version_loose(&raw.version).map_err(|e| bad("version", &raw.version, &e))?;
        let reqs = |table: BTreeMap<String, String>, key: &str| {
            table
                .into_iter()
                .map(|(c, v)| {
                    VersionReq::parse(&v)
                        .map(|r| (c.clone(), r))
                        .map_err(|e| bad(&format!("{key}.{c}"), &v, &e))
                })
                .collect::<Result<BTreeMap<_, _>, _>>()
        };
        let provides = raw
            .provides
            .into_iter()
            .map(|(c, v)| {
                parse_version_loose(&v)
                    .map(|v| (c.clone(), v))
                    .map_err(|e| bad(&format!("provides.{c}"), &v, &e))
            })
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        let defines = raw
            .events
            .defines
            .into_iter()
            .map(|(eid, ev)| {
                build_event(&eid, ev).map_err(|reason| ManifestError::Invalid {
                    plugin: plugin.clone(),
                    reason,
                })
            })
            .map(|r| r.map(|e| (e.id.clone(), e)))
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        commands::check_permissions(&id, &raw.named_permissions)?;
        let spawns = spawns::rules(&plugin, raw.spawns)?;
        Ok(Self {
            commands: BTreeMap::new(),
            named_permissions: raw.named_permissions,
            files: raw.files,
            cookies: raw.cookies,
            id,
            version,
            kind: raw.kind.checked(&plugin)?,
            roles: raw.roles,
            requires: reqs(raw.requires, "requires")?,
            optional: reqs(raw.optional, "optional")?,
            provides,
            permissions: raw.permissions,
            database: raw.database,
            limits: raw.limits,
            queries: raw.queries,
            events: raw.events.subs,
            defines,
            band: raw.band,
            spawns,
            blocks: raw.blocks,
            components: raw.components,
            dropped: raw.dropped,
        })
    }

    /// The permissions that the manifest asks for, sorted.
    #[must_use]
    pub fn requested(&self) -> Vec<String> {
        self.permissions.request.iter().cloned().collect()
    }

    /// The host events that the plugin subscribes to.
    #[must_use]
    pub fn subscribed(&self) -> Vec<&'static EventDef> {
        host_events()
            .iter()
            .filter(|e| self.events.contains_key(&e.id))
            .collect()
    }
}
