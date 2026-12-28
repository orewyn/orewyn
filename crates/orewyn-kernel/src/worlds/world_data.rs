//! `host:data`: what plugins store on a world
//! ([ADR-0440](../../../../docs/adr/ADR-0440-data-that-a-world-stores.md)).

use std::collections::BTreeSet;

use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::plugin_data;

use super::flight::Owner;
use super::share::Limit;
use super::{Op, Sender, Worlds, lock_err};

/// The values of the worlds, and what is left to save of them.
#[derive(Debug, Clone, Default)]
pub(super) struct WorldValues {
    held: imbl::OrdMap<String, Vec<u8>>,
    /// The worlds whose values changed since they were saved.
    changed: BTreeSet<String>,
}

/// One value of a world to store, as it waits for the end of the tick.
#[derive(Debug)]
pub struct WorldWrite {
    /// The world ID.
    pub world: String,
    /// The plugin that asks.
    pub plugin: String,
    /// The key.
    pub key: String,
    /// The entry as asked; empty removes the key.
    pub entry: Vec<u8>,
}

impl Worlds {
    /// The values of a world, as the kernel last took them in.
    ///
    /// # Errors
    ///
    /// A handle that is no world.
    pub fn world_data(&self, world: Handle) -> Result<Vec<u8>, String> {
        let world = self.known(world)?;
        let held = self.values_of(&world);
        Ok(self.flight.load().over(&Owner::World(world), held))
    }

    pub(crate) fn values_of(&self, world: &str) -> Vec<u8> {
        let values = self.values.read().ok();
        values
            .and_then(|v| v.held.get(world).cloned())
            .unwrap_or_default()
    }

    /// Publishes the values of a world as its save holds them.
    pub(crate) fn load_values(&self, world: &str, values: Vec<u8>) {
        if let Ok(mut book) = self.values.write() {
            book.held.insert(world.to_owned(), values);
        }
    }

    /// Publishes changed values of a world, which are now to be saved.
    pub(crate) fn change_values(&self, world: &str, values: Vec<u8>) {
        if let Ok(mut book) = self.values.write() {
            book.held.insert(world.to_owned(), values);
            book.changed.insert(world.to_owned());
        }
    }

    /// Forgets the values of a world that unloads or resets.
    pub(crate) fn forget_values(&self, world: &str) {
        if let Ok(mut book) = self.values.write() {
            book.held.remove(world);
            book.changed.remove(world);
        }
    }

    /// The worlds to save, which count as saved until they are marked again.
    pub(crate) fn take_changed_values(&self) -> BTreeSet<String> {
        let Ok(mut book) = self.values.write() else {
            return BTreeSet::new();
        };
        if book.changed.is_empty() {
            return BTreeSet::new();
        }
        std::mem::take(&mut book.changed)
    }

    /// Marks a world whose values were not written, so that it is tried again.
    pub(crate) fn keep_changed_values(&self, world: String) {
        if let Ok(mut book) = self.values.write() {
            book.changed.insert(world);
        }
    }

    /// Asks to set or remove one key of a world at the end of the tick.
    ///
    /// # Errors
    ///
    /// As [`plugin_data::checked`], a handle that is no world, or a limit that is passed.
    pub fn set_world_data(
        &self,
        by: &Sender<'_>,
        world: Handle,
        key: &str,
        entry: &[u8],
    ) -> Result<(), String> {
        let world = self.known(world)?;
        let held = self.values_of(&world);
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        q.share.write_room(by.plugin, entry.len())?;
        let flight = self.flight.load();
        let owner = Owner::World(world.clone());
        let now = q.data.worlds.entry(world.clone());
        let now = now.or_insert_with(|| flight.over(&owner, held));
        let value = plugin_data::checked(now, by.plugin, key, entry)?;
        *now = plugin_data::with(now, key, value)?;
        q.share.record(by.plugin, Limit::Data, 1, entry.len());
        let write = WorldWrite {
            world,
            plugin: by.plugin.to_owned(),
            key: key.to_owned(),
            entry: entry.to_vec(),
        };
        Self::push_locked(&mut q, by, Op::WorldData(write));
        Ok(())
    }
}
