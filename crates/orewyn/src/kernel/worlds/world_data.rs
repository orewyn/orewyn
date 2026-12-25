//! `host:data`: what plugins store on a world
//! ([ADR i0988](../../../../docs/adr/i0988-data-that-a-world-stores.md)).

use crate::plugin::contracts::Handle;
use orewyn_shared::world::plugin_data;

use super::{Op, Sender, Worlds, lock_err};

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
    /// The values of a world, as the last tick left them.
    ///
    /// # Errors
    ///
    /// A handle that is no world.
    pub fn world_data(&self, world: Handle) -> Result<Vec<u8>, String> {
        let world = self.known(world)?;
        Ok(self.values_of(&world))
    }

    pub(crate) fn values_of(&self, world: &str) -> Vec<u8> {
        let values = self.values.read().ok();
        values
            .and_then(|v| v.get(world).cloned())
            .unwrap_or_default()
    }

    /// Publishes the values of a world; empty forgets them.
    pub(crate) fn set_values(&self, world: &str, values: Vec<u8>) {
        if let Ok(mut held) = self.values.write() {
            if values.is_empty() {
                held.remove(world);
            } else {
                held.insert(world.to_owned(), values);
            }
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
        let used = q.data.spend(by.plugin, entry.len())?;
        let now = q.data.worlds.entry(world.clone()).or_insert(held);
        let value = plugin_data::checked(now, by.plugin, key, entry)?;
        *now = plugin_data::with(now, key, value)?;
        q.data.record(by.plugin, used);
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
