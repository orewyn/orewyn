//! The smaller tables of a manifest.

use std::collections::BTreeSet;

use serde::Deserialize;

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

/// A component type that the plugin defines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentDef {
    /// Bytes in one row. The layout is fixed plain data.
    pub size: u32,
}
