//! A change of a plugin's folder while the instance runs
//! ([ADR i0527](../../../docs/adr/i0527-nested-settings-and-changes.md)).

use crate::model::{FolderChange, Input};

use crate::kernel::tick::State;
use crate::kernel::{BusMessage, SETTINGS_SENDER};

impl State {
    /// Takes the new folder at this tick and tells every copy that reads it:
    /// the plugin's own and those of its child IDs.
    pub(crate) fn folder_changed(&mut self, change: FolderChange) {
        let paths = self.worlds.change_plugin_folder(&change);
        if paths.is_empty() {
            return;
        }
        let plugin = change.plugin.clone();
        self.note(|| Input::Folder(Box::new(change)));
        let readers: Vec<(String, String, u64)> = self
            .slots
            .iter()
            .filter(|s| s.on && reads(s.id().as_str(), &plugin))
            .map(|s| {
                (
                    s.id().as_str().to_owned(),
                    s.world.clone().unwrap_or_default(),
                    s.region.map_or(0, |r| r.0),
                )
            })
            .collect();
        for copy in readers {
            self.inboxes.entry(copy).or_default().push(BusMessage {
                from: SETTINGS_SENDER.to_owned(),
                from_region: None,
                seq: 0,
                payload: paths.join("\n").into_bytes(),
            });
        }
    }
}

/// Whether `plugin` reads the folder of `owner`: its own or a parent's.
fn reads(plugin: &str, owner: &str) -> bool {
    plugin
        .strip_prefix(owner)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}
