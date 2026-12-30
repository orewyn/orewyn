//! The reload sets of a recording.

use serde::{Deserialize, Serialize};

use super::hex_bytes;

/// A file of a reload set: a package that was added or changed, or removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReloadFile {
    /// The file name in the plugin directory.
    pub name: String,
    /// The package bytes, as hex; `None` for a package that was removed.
    #[serde(with = "hex_bytes")]
    pub bytes: Option<Vec<u8>>,
}

/// A reload set as the tick that applied it saw it
/// ([ADR-0067](../../../../docs/adr/ADR-0067-reload-in-replay.md)).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ReloadRecord {
    /// The packages of the set.
    pub files: Vec<ReloadFile>,
    /// The text of the config file, when it is part of the set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<String>,
}
