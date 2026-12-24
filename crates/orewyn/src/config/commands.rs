//! The `[commands]` table.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The commands of the instance.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct CommandsFile {
    /// Built-in commands that are turned off.
    pub disabled: Vec<String>,
    /// The level of a named permission, in place of the plugin's default.
    pub permissions: BTreeMap<String, u8>,
}
