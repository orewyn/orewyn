//! The `[commands]` table.

use std::collections::BTreeMap;

use orewyn_model::model::permission::PermissionLevel;
use serde::{Deserialize, Serialize};

/// The commands of the instance.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct CommandsFile {
    /// The commands that are turned off, by name.
    pub disabled: Vec<String>,
    /// The level of a permission, or `false` for none, in place of its default.
    pub permissions: BTreeMap<String, PermissionLevel>,
}

impl CommandsFile {
    /// The level of each permission that the config names.
    #[must_use]
    pub fn levels(&self) -> BTreeMap<String, u8> {
        let set = self.permissions.iter();
        set.map(|(name, level)| (name.clone(), level.0)).collect()
    }
}

/// The keys `broadcast-console-to-ops` and `broadcast-rcon-to-ops`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BroadcastToOps {
    /// Operators hear what the console's commands did.
    pub console: bool,
    /// Operators hear what RCON's commands did.
    pub rcon: bool,
}
