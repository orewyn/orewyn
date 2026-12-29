//! Command storage: compounds by ID, kept for the instance. The tick changes it, and plugins
//! read it beside the tick, so [`Worlds`](crate::kernel::worlds::Worlds) holds it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

use super::NbtCall;
use crate::kernel::tick::State;
use crate::model::{Applied, CommandStore, empty_compound};

/// The most storages that one namespace holds.
const MOST_STORAGES: usize = 4096;

/// The command storages that were read or changed, by namespace and path.
#[derive(Debug, Default)]
pub(crate) struct CommandStorages {
    /// Where they are kept; without it they last until the instance stops.
    store: Option<Arc<dyn CommandStore>>,
    loaded: BTreeMap<String, Storages>,
    /// The namespaces to save.
    changed: BTreeSet<String>,
}

/// The storages of one namespace, by path.
type Storages = BTreeMap<String, Vec<u8>>;

impl CommandStorages {
    /// The storages of a namespace: those in memory, else the saved ones, which stay in
    /// memory. A namespace that nothing was stored in takes no memory.
    fn namespace(&mut self, namespace: &str) -> Result<Option<&Storages>, String> {
        if !self.loaded.contains_key(namespace) {
            let saved = self.store.as_deref().map(|s| s.load(namespace));
            let saved = saved.transpose().inspect_err(|e| {
                tracing::error!(exception.message = %e, "cannot read the command storage");
            })?;
            if let Some(saved) = saved.filter(|all| !all.is_empty()) {
                self.loaded.insert(namespace.to_owned(), saved);
            }
        }
        Ok(self.loaded.get(namespace))
    }

    /// The compound of a storage, empty where nothing was stored, as in vanilla.
    pub(crate) fn compound(&mut self, namespace: &str, path: &str) -> Result<Vec<u8>, String> {
        let held = self.namespace(namespace)?.and_then(|all| all.get(path));
        Ok(held.map_or_else(empty_compound, Clone::clone))
    }

    /// Runs a call on one storage; returns the answer of a read.
    fn call(
        &mut self,
        namespace: &str,
        path: &str,
        call: &NbtCall,
    ) -> Result<Option<Vec<u8>>, String> {
        let held = self.namespace(namespace)?;
        let data = held.and_then(|all| all.get(path));
        match call.apply(data.map_or(&[][..], Vec::as_slice), &[])? {
            Applied::Answer(answer) => return Ok(Some(answer)),
            Applied::Unchanged => {}
            Applied::Changed(new, _) => {
                let full = held.is_some_and(|all| all.len() >= MOST_STORAGES);
                if full && data.is_none() {
                    return Err(format!(
                        "a namespace holds at most {MOST_STORAGES} storages"
                    ));
                }
                let all = self.loaded.entry(namespace.to_owned()).or_default();
                all.insert(path.to_owned(), new);
                self.changed.insert(namespace.to_owned());
            }
        }
        Ok(None)
    }

    /// Writes what changed and returns the namespaces that were not written.
    fn save(&mut self) -> Vec<String> {
        let Some(store) = self.store.clone() else {
            return Vec::new();
        };
        let mut failed = Vec::new();
        for namespace in std::mem::take(&mut self.changed) {
            let Some(all) = self.loaded.get(&namespace) else {
                continue;
            };
            if let Err(e) = store.save(&namespace, all) {
                tracing::error!(exception.message = %e, "cannot save the command storage");
                failed.push(format!("command storage of {namespace}"));
                self.changed.insert(namespace);
            }
        }
        failed
    }
}

/// The command storage that the tick and the reads of plugins share.
pub(crate) type SharedStorages = Mutex<CommandStorages>;

impl crate::kernel::worlds::Worlds {
    /// Keeps the command storage in `store`, from the start of the instance.
    pub(crate) fn keep_command_storage(&self, store: Option<Arc<dyn CommandStore>>) {
        let mut held = self.storages.lock().unwrap_or_else(PoisonError::into_inner);
        held.store = store;
    }

    /// The network NBT of the compound of a command storage, as the last changes left it.
    ///
    /// # Errors
    ///
    /// The saved storage cannot be read.
    pub fn command_storage(&self, namespace: &str, path: &str) -> Result<Vec<u8>, String> {
        let mut held = self.storages.lock().unwrap_or_else(PoisonError::into_inner);
        held.compound(namespace, path)
    }
}

impl State {
    pub(super) fn storage_data(
        &mut self,
        namespace: &str,
        path: &str,
        call: &NbtCall,
    ) -> Result<Option<Vec<u8>>, String> {
        let storages = self.worlds.storages.lock();
        let mut storages = storages.unwrap_or_else(PoisonError::into_inner);
        storages.call(namespace, path, call)
    }

    /// Writes the command storage that changed and returns what was not written.
    pub(crate) fn save_command_storage(&mut self) -> Vec<String> {
        let storages = self.worlds.storages.lock();
        let failed = storages.unwrap_or_else(PoisonError::into_inner).save();
        self.save_failed(failed.len() as u64);
        failed
    }
}
