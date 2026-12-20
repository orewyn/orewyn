//! The manifest of one plugin.

use std::collections::{BTreeMap, BTreeSet};

use semver::{Version, VersionReq};
use serde::Deserialize;

use crate::error::ManifestError;
use crate::events::EVENTS;
use crate::id::PluginId;

mod check;

/// Foundation or extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Implements an engine contract.
    Foundation,
    /// Adds game logic.
    Extension,
}

/// Where a plugin runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// In a game instance.
    Game,
    /// In a proxy instance.
    Proxy,
}

/// The scopes a plugin is safe at. Only the instance scope runs in 0.0.2.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scaling {
    /// The scopes, such as `instance`, `world` and `region`.
    #[serde(default)]
    pub safe: Vec<String>,
}

/// The permissions a plugin asks for. The admin approves each one in the config.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Permissions {
    /// Network access. Plugins open no sockets, so only `false` is valid.
    #[serde(default)]
    pub network: bool,
    /// Cluster services. They come with cluster scope.
    #[serde(default)]
    pub cluster_services: Vec<String>,
    /// The permissions, such as `host:players/read`.
    #[serde(default)]
    pub request: BTreeSet<String>,
}

/// A static query: the columns a plugin reads and writes.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    /// Components that arrive as columns. A row needs all of them.
    #[serde(default)]
    pub read: Vec<String>,
    /// Components that the plugin returns as write columns.
    #[serde(default)]
    pub write: Vec<String>,
    /// More components that a row must have.
    #[serde(default)]
    pub with: Vec<String>,
    /// Components that a row must not have.
    #[serde(default)]
    pub without: Vec<String>,
}

/// An event subscription.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventSub {
    /// The fields that the plugin sets.
    #[serde(default)]
    pub sets: Vec<String>,
}

/// A component type that the plugin defines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentDef {
    /// Bytes in one row. The layout is fixed plain data.
    pub size: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    id: String,
    version: String,
    kind: Kind,
    #[serde(default = "default_roles")]
    roles: Vec<Role>,
    #[serde(default)]
    requires: BTreeMap<String, String>,
    #[serde(default)]
    optional: BTreeMap<String, String>,
    #[serde(default)]
    provides: BTreeMap<String, String>,
    #[serde(default)]
    scaling: Scaling,
    #[serde(default)]
    permissions: Permissions,
    #[serde(default)]
    queries: BTreeMap<String, Query>,
    #[serde(default)]
    events: BTreeMap<String, EventSub>,
    #[serde(default)]
    components: BTreeMap<String, ComponentDef>,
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
    /// Foundation or extension.
    pub kind: Kind,
    /// Where it runs.
    pub roles: Vec<Role>,
    /// Contracts it needs. It does not load without them.
    pub requires: BTreeMap<String, VersionReq>,
    /// Contracts it uses if they are there.
    pub optional: BTreeMap<String, VersionReq>,
    /// Contracts it implements, with their versions.
    pub provides: BTreeMap<String, Version>,
    /// Scopes.
    pub scaling: Scaling,
    /// Permissions it asks for.
    pub permissions: Permissions,
    /// Static queries by name.
    pub queries: BTreeMap<String, Query>,
    /// Event subscriptions by event ID.
    pub events: BTreeMap<String, EventSub>,
    /// Component types it defines, by component ID.
    pub components: BTreeMap<String, ComponentDef>,
}

/// Parses `1`, `1.4` or `1.4.0` as a version.
///
/// # Errors
///
/// Fails if the text is not a version.
pub fn parse_version_loose(s: &str) -> Result<Version, semver::Error> {
    let dots = s.matches('.').count();
    match dots {
        0 => Version::parse(&format!("{s}.0.0")),
        1 => Version::parse(&format!("{s}.0")),
        _ => Version::parse(s),
    }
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
        Ok(manifest)
    }

    fn from_raw(raw: Raw) -> Result<Self, ManifestError> {
        let id: PluginId = raw.id.parse()?;
        let plugin = id.to_string();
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
        Ok(Self {
            id,
            version,
            kind: raw.kind,
            roles: raw.roles,
            requires: reqs(raw.requires, "requires")?,
            optional: reqs(raw.optional, "optional")?,
            provides,
            scaling: raw.scaling,
            permissions: raw.permissions,
            queries: raw.queries,
            events: raw.events,
            components: raw.components,
        })
    }

    /// The permissions that the manifest asks for, sorted.
    #[must_use]
    pub fn requested(&self) -> Vec<String> {
        self.permissions.request.iter().cloned().collect()
    }

    /// The event definition of each subscription.
    #[must_use]
    pub fn subscribed(&self) -> Vec<&'static crate::events::EventDef> {
        EVENTS
            .iter()
            .filter(|e| self.events.contains_key(e.id))
            .collect()
    }
}
