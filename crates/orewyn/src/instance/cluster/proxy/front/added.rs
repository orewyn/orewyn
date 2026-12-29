//! The registry entries that a game instance adds, which its edge sends after vanilla's
//! ([ADR-2615](../../../../../../../docs/adr/ADR-2615-plugins-add-registry-entries-as-data.md)).
//! They come over the link, so they are held to the limits of their loader again.

use std::collections::BTreeMap;
use std::sync::{MutexGuard, PoisonError};

use anyhow::{Context as _, bail, ensure};
use orewyn_model::wire::{Decode as _, Nbt};
use orewyn_registry::{MAX_ENTRIES, MAX_REGISTRY_BYTES, REGISTRIES, valid_id};

use super::game::GameEdge;
use crate::model::RegistrySync;

/// The entries of each registry, in the order of their numbers.
#[derive(Default)]
pub(super) struct Added(BTreeMap<String, Vec<(String, Nbt)>>);

impl Added {
    /// Takes the entries of one registry, such as `minecraft:enchantment`.
    fn take(&mut self, registry: String, entries: Vec<(String, Vec<u8>)>) -> anyhow::Result<()> {
        let folder = registry.strip_prefix("minecraft:").unwrap_or_default();
        ensure!(
            REGISTRIES.contains(&folder) && !self.0.contains_key(&registry),
            "entries for a registry that takes none, or twice"
        );
        let held: usize = self.0.values().map(Vec::len).sum();
        ensure!(
            held.saturating_add(entries.len()) <= MAX_ENTRIES,
            "more than {MAX_ENTRIES} added entries"
        );
        let mut size = 0usize;
        let mut read = Vec::new();
        for (id, bytes) in entries {
            size = size.saturating_add(id.len()).saturating_add(bytes.len());
            ensure!(valid_id(&id), "an added entry without an ID");
            ensure!(
                size <= MAX_REGISTRY_BYTES,
                "a registry with more than {MAX_REGISTRY_BYTES} bytes of added entries"
            );
            let mut rest = bytes.as_slice();
            let data = Nbt::decode(&mut rest).context("the data of an added entry")?;
            if !rest.is_empty() {
                bail!("bytes after the data of an added entry");
            }
            read.push((id, data));
        }
        self.0.insert(registry, read);
        Ok(())
    }

    /// Puts the entries after those of `sync`.
    pub(super) fn add_to(&self, sync: &mut RegistrySync) {
        for (registry, names) in &mut sync.registries {
            for (id, data) in self.0.get(registry).into_iter().flatten() {
                names.push(id.clone());
                sync.data
                    .insert((registry.clone(), id.clone()), data.clone());
            }
        }
    }
}

impl GameEdge {
    pub(super) fn lock_added(&self) -> MutexGuard<'_, Added> {
        self.added.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes the entries of one registry. They count for the edge that the first view makes.
    pub(in crate::instance::cluster::proxy) fn added(
        &self,
        registry: String,
        entries: Vec<(String, Vec<u8>)>,
    ) -> anyhow::Result<()> {
        ensure!(self.spawns.get().is_none(), "added entries after the view");
        self.lock_added().take(registry, entries)
    }
}
