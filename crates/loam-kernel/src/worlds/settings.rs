//! What each plugin reads of its folder
//! ([ADR 0480](../../../../docs/adr/0480-a-folder-for-each-plugin.md)).

use std::collections::BTreeMap;

use super::Worlds;

/// The folder of one plugin, as it was read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginFolder {
    /// The values of its `config.toml`, as text.
    pub values: BTreeMap<String, String>,
    /// Every file, by its path in the folder.
    pub files: BTreeMap<String, Vec<u8>>,
}

impl Worlds {
    /// Adds the folders of plugins that have none yet, by plugin ID. A folder
    /// that is loaded stays as it was: a restart applies a change.
    pub fn add_plugin_folders(&self, folders: BTreeMap<String, PluginFolder>) {
        if let Ok(mut all) = self.folders.write() {
            for (id, folder) in folders {
                all.entry(id).or_insert(folder);
            }
        }
    }

    /// The settings that a plugin reads: those of its own `config.toml`, then
    /// those of its parent IDs for keys that it does not set
    /// (`acme:guard/fly` reads `acme:guard` too).
    #[must_use]
    pub fn plugin_values(&self, plugin: &str) -> BTreeMap<String, String> {
        let Ok(all) = self.folders.read() else {
            return BTreeMap::new();
        };
        let mut out = BTreeMap::new();
        let mut id = plugin;
        loop {
            for (k, v) in all.get(id).map(|f| &f.values).into_iter().flatten() {
                out.entry(k.clone()).or_insert_with(|| v.clone());
            }
            match id.rsplit_once('/') {
                Some((parent, _)) => id = parent,
                None => return out,
            }
        }
    }

    /// The paths of the files in a plugin's own folder, in order.
    #[must_use]
    pub fn plugin_file_names(&self, plugin: &str) -> Vec<String> {
        self.folders.read().map_or_else(
            |_| Vec::new(),
            |all| {
                all.get(plugin)
                    .map(|f| f.files.keys().cloned().collect())
                    .unwrap_or_default()
            },
        )
    }

    /// One file of a plugin's own folder.
    #[must_use]
    pub fn plugin_file(&self, plugin: &str, path: &str) -> Option<Vec<u8>> {
        self.folders
            .read()
            .ok()?
            .get(plugin)?
            .files
            .get(path)
            .cloned()
    }
}
