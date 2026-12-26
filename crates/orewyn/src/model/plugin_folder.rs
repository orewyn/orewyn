//! The folder of one plugin, as it was read
//! ([ADR-0219](../../../../docs/adr/ADR-0219-a-folder-for-each-plugin.md)).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::link::{EdgeEvent, EdgeLink};

/// The folder of one plugin, as it was read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginFolder {
    /// The values of its `config.toml`, as text.
    pub values: BTreeMap<String, String>,
    /// Every file, by its path in the folder.
    pub files: BTreeMap<String, Vec<u8>>,
}

/// What changed in a folder while the instance ran. It names only what differs,
/// so it does not undo what a plugin added since the disk was read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderChange {
    /// The plugin whose folder it is.
    pub plugin: String,
    /// The new bytes of each file that differs; `None` for one that is gone.
    pub files: BTreeMap<String, Option<Vec<u8>>>,
    /// The new values, when `config.toml` is one of them.
    pub values: Option<BTreeMap<String, String>>,
}

impl EdgeLink {
    /// Tells the kernel that the folder of a plugin changed; `false` when the
    /// queue is full and the caller has to try again.
    #[must_use]
    pub fn folder(&self, change: FolderChange) -> bool {
        let sent = self
            .presence
            .try_send(EdgeEvent::Folder(Box::new(change)))
            .is_ok();
        self.bell.notify_one();
        sent
    }
}
