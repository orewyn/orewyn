//! Command storage: compounds by ID, kept for the instance.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use super::NbtCall;
use crate::kernel::tick::State;
use crate::model::Applied;

/// The most storages that one namespace holds.
const MOST_STORAGES: usize = 4096;

/// The command storages that were read or changed, by namespace and path.
#[derive(Debug, Default)]
pub(crate) struct CommandStorages {
    loaded: BTreeMap<String, Storages>,
    /// The namespaces to save.
    changed: BTreeSet<String>,
}

/// The storages of one namespace, by path.
pub(crate) type Storages = BTreeMap<String, Vec<u8>>;

impl State {
    /// The storages of a namespace as they are now: those in memory, else the saved ones.
    pub(crate) fn command_storages(&self, namespace: &str) -> Result<Cow<'_, Storages>, String> {
        if let Some(held) = self.command_storage.loaded.get(namespace) {
            return Ok(Cow::Borrowed(held));
        }
        let store = self.player_settings.command_storage.as_deref();
        let saved = store.map_or_else(|| Ok(BTreeMap::new()), |s| s.load(namespace));
        saved.map(Cow::Owned).inspect_err(|e| {
            tracing::error!(exception.message = %e, "cannot read the command storage");
        })
    }

    pub(super) fn storage_data(
        &mut self,
        namespace: &str,
        path: &str,
        call: &NbtCall,
    ) -> Result<Option<Vec<u8>>, String> {
        if !self.command_storage.loaded.contains_key(namespace) {
            let held = self.command_storages(namespace)?.into_owned();
            self.command_storage
                .loaded
                .insert(namespace.to_owned(), held);
        }
        let all = self
            .command_storage
            .loaded
            .entry(namespace.to_owned())
            .or_default();
        let data = all.get(path).map_or(&[][..], Vec::as_slice);
        match call.action.apply(&call.path, data, &[])? {
            Applied::Answer(answer) => return Ok(Some(answer)),
            Applied::Unchanged => {}
            Applied::Changed(new) => {
                if all.len() >= MOST_STORAGES && !all.contains_key(path) {
                    return Err(format!(
                        "a namespace holds at most {MOST_STORAGES} storages"
                    ));
                }
                all.insert(path.to_owned(), new);
                self.command_storage.changed.insert(namespace.to_owned());
            }
        }
        Ok(None)
    }

    /// Writes the command storage that changed and returns what was not written.
    pub(crate) fn save_command_storage(&mut self) -> Vec<String> {
        let Some(store) = self.player_settings.command_storage.clone() else {
            return Vec::new();
        };
        let mut failed = Vec::new();
        let changed = std::mem::take(&mut self.command_storage.changed);
        for namespace in changed {
            let Some(all) = self.command_storage.loaded.get(&namespace) else {
                continue;
            };
            if let Err(e) = store.save(&namespace, all) {
                tracing::error!(exception.message = %e, "cannot save the command storage");
                failed.push(format!("command storage of {namespace}"));
                self.command_storage.changed.insert(namespace);
            }
        }
        self.save_failed(failed.len() as u64);
        failed
    }
}
