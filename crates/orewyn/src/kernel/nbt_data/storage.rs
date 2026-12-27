//! Command storage: compounds by ID, kept for the instance.

use std::collections::{BTreeMap, BTreeSet};

use super::{Applied, NbtCall, apply};
use crate::kernel::tick::State;
use crate::model::{MAX_DATA_BYTES, compound};
use crate::wire::encode_to_vec;

/// The most storages that one namespace holds.
const MOST_STORAGES: usize = 4096;

/// The command storages that were read or changed, by namespace and path.
#[derive(Debug, Default)]
pub(crate) struct CommandStorages {
    loaded: BTreeMap<String, BTreeMap<String, Vec<u8>>>,
    /// The namespaces to save.
    changed: BTreeSet<String>,
}

impl State {
    pub(super) fn storage_data(
        &mut self,
        namespace: &str,
        path: &str,
        call: &NbtCall,
    ) -> Result<Option<Vec<u8>>, String> {
        if !self.command_storage.loaded.contains_key(namespace) {
            let store = self.player_settings.command_storage.as_deref();
            let held = store.map_or_else(|| Ok(BTreeMap::new()), |s| s.load(namespace))?;
            self.command_storage
                .loaded
                .insert(namespace.to_owned(), held);
        }
        let all = self
            .command_storage
            .loaded
            .entry(namespace.to_owned())
            .or_default();
        let data = compound(all.get(path).map_or(&[], Vec::as_slice))?;
        match apply(&data, call, &[])? {
            Applied::Answer(answer) => return Ok(Some(answer)),
            Applied::Unchanged => {}
            Applied::Changed(new) => {
                let bytes = encode_to_vec(&new);
                if bytes.len() > MAX_DATA_BYTES {
                    return Err(format!("a storage holds at most {MAX_DATA_BYTES} bytes"));
                }
                if all.len() >= MOST_STORAGES && !all.contains_key(path) {
                    return Err(format!("a namespace holds at most {MOST_STORAGES} storages"));
                }
                all.insert(path.to_owned(), bytes);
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
