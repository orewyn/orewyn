//! What each plugin reads of its folder
//! ([ADR 0580](../../../../docs/adr/0580-a-folder-for-each-plugin.md)).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, RwLock};

pub use crate::model::{FolderChange, PluginFolder};

use super::Worlds;

/// A key that a plugin added, on its way to the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderWrite {
    /// The plugin whose folder has the file.
    pub plugin: String,
    /// The path of the file in the folder.
    pub path: String,
    /// The dotted key.
    pub key: String,
    /// The value, written as TOML.
    pub value: String,
    /// The comment above the key; may be empty.
    pub comment: String,
    /// Makes the change: the kernel does not know TOML.
    pub edit: fn(&str, &FolderWrite) -> Option<Edited>,
}

/// A file with a key added, and the values when it is `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edited {
    /// The new text of the file.
    pub text: String,
    /// The new values of the folder.
    pub values: Option<BTreeMap<String, String>>,
}

/// The folders of the plugins and the keys that wait for their files.
#[derive(Debug, Default)]
pub(super) struct Folders {
    read: RwLock<BTreeMap<String, PluginFolder>>,
    /// Keys that plugins added in this tick.
    added: Mutex<Vec<FolderWrite>>,
    writes: Mutex<Vec<FolderWrite>>,
    /// Whether something writes the added keys.
    saves: AtomicBool,
}

impl Worlds {
    /// Adds the folders of plugins that have none yet, by plugin ID. A folder
    /// that is loaded stays as it was: a change on disk arrives with
    /// [`Worlds::set_plugin_folder`].
    pub fn add_plugin_folders(&self, folders: BTreeMap<String, PluginFolder>) {
        if let Ok(mut all) = self.folders.read.write() {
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
        let Ok(all) = self.folders.read.read() else {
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
        self.folders.read.read().map_or_else(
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
            .read
            .read()
            .ok()?
            .get(plugin)?
            .files
            .get(path)
            .cloned()
    }

    /// Every plugin that has a folder.
    #[must_use]
    pub fn folder_owners(&self) -> Vec<String> {
        self.folders
            .read
            .read()
            .map_or_else(|_| Vec::new(), |all| all.keys().cloned().collect())
    }

    /// The folder of one plugin.
    #[must_use]
    pub fn plugin_folder(&self, plugin: &str) -> Option<PluginFolder> {
        self.folders.read.read().ok()?.get(plugin).cloned()
    }

    /// Applies a change to the folder of a plugin and gives the paths of the
    /// files that now differ from before.
    pub fn change_plugin_folder(&self, change: &FolderChange) -> Vec<String> {
        let Ok(mut all) = self.folders.read.write() else {
            return Vec::new();
        };
        let folder = all.entry(change.plugin.clone()).or_default();
        let mut changed = Vec::new();
        for (path, bytes) in &change.files {
            let differs = folder.files.get(path) != bytes.as_ref();
            match bytes {
                Some(bytes) => folder.files.insert(path.clone(), bytes.clone()),
                None => folder.files.remove(path),
            };
            if differs {
                changed.push(path.clone());
            }
        }
        if let Some(values) = &change.values {
            folder.values.clone_from(values);
        }
        changed
    }

    /// Says that something writes added keys to the disk. A replay has nothing
    /// that does, so it changes no file.
    pub fn save_folder_writes(&self) {
        self.folders.saves.store(true, Ordering::Relaxed);
    }

    /// Takes a key that a plugin added. It applies at the next tick, so that
    /// every copy reads the same folder during a tick, whichever thread ran
    /// first.
    pub(crate) fn add_folder_key(&self, write: FolderWrite) {
        if let Ok(mut all) = self.folders.added.lock() {
            all.push(write);
        }
    }

    /// The keys that plugins added, in an order that no thread decides.
    pub(crate) fn take_added_keys(&self) -> Vec<FolderWrite> {
        let mut all = self
            .folders
            .added
            .lock()
            .map(|mut all| std::mem::take(&mut *all))
            .unwrap_or_default();
        all.sort_by(|a, b| {
            (&a.plugin, &a.path, &a.key, &a.value, &a.comment)
                .cmp(&(&b.plugin, &b.path, &b.key, &b.value, &b.comment))
        });
        all
    }

    /// Queues a key for the file, when something writes it.
    pub(crate) fn queue_folder_write(&self, write: FolderWrite) {
        if self.folders.saves.load(Ordering::Relaxed)
            && let Ok(mut all) = self.folders.writes.lock()
        {
            all.push(write);
        }
    }

    /// The keys that wait for their files.
    #[must_use]
    pub fn take_folder_writes(&self) -> Vec<FolderWrite> {
        self.folders
            .writes
            .lock()
            .map(|mut all| std::mem::take(&mut *all))
            .unwrap_or_default()
    }
}
