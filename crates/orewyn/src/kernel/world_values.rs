//! The values that plugins store on the worlds: read from the save when a world loads,
//! written when the tick applies them and saved
//! ([ADR i0988](../../../docs/adr/i0988-data-that-a-world-stores.md)).

use std::collections::BTreeSet;

use orewyn_shared::world::plugin_data;

use crate::kernel::tick::State;
use crate::kernel::worlds::WorldWrite;

/// How often changed values are saved, vanilla's autosave interval.
const SAVE_EVERY: u64 = 6000;

/// What the kernel remembers of the saved values.
#[derive(Debug, Default)]
pub(crate) struct WorldValues {
    /// The worlds whose values changed since they were saved.
    changed: BTreeSet<String>,
    /// The worlds whose save could not be read: it is never written over.
    unread: BTreeSet<String>,
}

impl State {
    /// Reads the values of a world that loads.
    pub(crate) fn load_values(&mut self, world: &str) {
        let Some(saved) = self.commands.world_values.get(world) else {
            return;
        };
        match saved.read() {
            Ok(values) => self.worlds.set_values(world, values),
            Err(e) => {
                tracing::error!("the plugin values of `{world}` were not read: {e}");
                self.world_values.unread.insert(world.to_owned());
            }
        }
    }

    /// Forgets the values of a world that unloads or resets.
    pub(crate) fn forget_values(&mut self, world: &str) {
        self.worlds.set_values(world, Vec::new());
        self.world_values.changed.remove(world);
    }

    /// [`Op::WorldData`](crate::kernel::worlds::Op::WorldData). The writes of a tick apply by
    /// plugin and not as they were asked, so what the plugin may do is checked again.
    pub(crate) fn write_world_data(&mut self, write: &WorldWrite) {
        if self.worlds.row(&write.world).is_none() {
            return;
        }
        let now = self.worlds.values_of(&write.world);
        let next = plugin_data::checked(&now, &write.plugin, &write.key, &write.entry)
            .and_then(|value| plugin_data::with(&now, &write.key, value));
        if let Ok(next) = next
            && next != now
        {
            self.worlds.set_values(&write.world, next);
            self.world_values.changed.insert(write.world.clone());
        }
    }

    /// The periodic save of the values.
    pub(crate) fn autosave_values(&mut self) {
        if self.autosaves() && self.tick.is_multiple_of(SAVE_EVERY) {
            self.save_values();
        }
    }

    /// Writes the values of each world that changed and has a save, and returns what was not
    /// written; that is tried again.
    pub(crate) fn save_values(&mut self) -> Vec<String> {
        let mut failed = Vec::new();
        for world in std::mem::take(&mut self.world_values.changed) {
            let Some(saved) = self.commands.world_values.get(&world) else {
                continue;
            };
            let written = if self.world_values.unread.contains(&world) {
                Err(std::io::Error::other("its file could not be read"))
            } else {
                saved.write(&self.worlds.values_of(&world))
            };
            if let Err(e) = written {
                tracing::warn!("the plugin values of `{world}` were not saved: {e}");
                failed.push(format!("the plugin values of {world}"));
                self.world_values.changed.insert(world);
            }
        }
        self.save_failed(failed.len() as u64);
        failed
    }
}
