//! The `[commands]` table.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The commands of the instance.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct CommandsFile {
    /// The commands that are turned off, by name.
    pub disabled: Vec<String>,
    /// The level of a named permission, in place of the plugin's default.
    pub permissions: BTreeMap<String, u8>,
}

/// The keys `broadcast-console-to-ops` and `broadcast-rcon-to-ops`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BroadcastToOps {
    /// Operators hear what the console's commands did.
    pub console: bool,
    /// Operators hear what RCON's commands did.
    pub rcon: bool,
}
