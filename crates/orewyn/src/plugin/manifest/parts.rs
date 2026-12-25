//! The smaller tables of a manifest.

use std::collections::{BTreeMap, BTreeSet};

use semver::Version;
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
    /// The cluster-scope contracts that the plugin calls, by name
    /// ([ADR i1075](../../../../docs/adr/i1075-cluster-providers-run-on-the-service-instance.md)).
    #[serde(default)]
    pub cluster_services: Vec<String>,
    /// The permissions, such as `host:players/read`.
    #[serde(default)]
    pub request: BTreeSet<String>,
}

/// The most `limits.hard-deadline-ms` that a manifest can ask for, one second.
pub const MAX_HARD_DEADLINE_MS: u64 = 1000;

/// The most `limits.memory-mib` that a manifest can ask for.
pub const MAX_MEMORY_MIB: u32 = 4096;

/// Higher call limits than the instance's, for a plugin that needs them. They
/// apply only when the config sets `raise-limits` for the plugin, and never
/// lower a limit ([ADR 0651](../../../../docs/adr/0651-plugins-ask-for-higher-call-limits.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct CallLimits {
    /// A call over this many milliseconds traps.
    pub hard_deadline_ms: Option<u64>,
    /// Memory for each copy, in MiB.
    pub memory_mib: Option<u32>,
}

/// Where a plugin asks for its database tables. Needs the permission
/// `host:database/use`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DatabaseRequest {
    /// Put before each table name.
    #[serde(default)]
    pub prefix: String,
    /// Put after each table name.
    #[serde(default)]
    pub suffix: String,
    /// A schema of the plugin's own; empty for the shared one.
    #[serde(default)]
    pub schema: String,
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
    /// The schema version of each component in `read` that the plugin reads;
    /// a component not listed is read at version 1.
    #[serde(default, rename = "read-versions")]
    pub read_versions: BTreeMap<String, u32>,
    /// More components that a row must have.
    #[serde(default)]
    pub with: Vec<String>,
    /// Components that a row must not have.
    #[serde(default)]
    pub without: Vec<String>,
}

/// A component type that the plugin defines.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentDef {
    /// Bytes in one row. The layout is fixed plain data.
    pub size: u32,
    /// The schema version, a positive integer. A new layout needs a higher one.
    #[serde(default = "first_version")]
    pub version: u32,
    /// The older versions that the plugin migrates rows from.
    #[serde(default, rename = "migrates-from")]
    pub migrates_from: Vec<u32>,
}

const fn first_version() -> u32 {
    1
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
