//! The values that plugins store on the worlds: read from the save when a world loads,
//! written when the tick applies them and saved
//! ([ADR-0440](../../../docs/adr/ADR-0440-data-that-a-world-stores.md)).

use orewyn_shared::world::plugin_data;
use std::sync::Arc;

use crate::kernel::tick::State;
use crate::kernel::worlds::WorldWrite;

/// How often changed values are saved, vanilla's autosave interval.
const SAVE_EVERY: u64 = 6000;

impl State {
    /// Reads the values of a world that loads. A save that cannot be read is dropped from
    /// the saved worlds, so it is never written over.
    pub(crate) fn load_values(&mut self, world: &str) {
        let Some(saved) = self.commands.world_values.get(world) else {
            return;
        };
        match saved.read() {
            Ok(values) => self.worlds.load_values(world, values),
            Err(e) => {
                tracing::error!(
                    minecraft.world.id = %world,
                    exception.message = %e,
                    "the plugin values were not read"
                );
                Arc::make_mut(&mut self.commands).world_values.remove(world);
            }
        }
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
            self.worlds.change_values(&write.world, next);
        }
    }

    /// The periodic save of the values.
    pub(crate) fn autosave_values(&mut self) {
        if self.autosaves() && self.tick.is_multiple_of(SAVE_EVERY) {
            self.save_values();
            self.save_maps();
            self.save_command_storage();
            self.save_scoreboard();
        }
    }

    /// Writes the values of each world that changed and has a save, and returns what was not
    /// written; that is tried again.
    pub(crate) fn save_values(&mut self) -> Vec<String> {
        let mut failed = Vec::new();
        for world in self.worlds.take_changed_values() {
            let Some(saved) = self.commands.world_values.get(&world) else {
                continue;
            };
            if let Err(e) = saved.write(&self.worlds.values_of(&world)) {
                tracing::warn!(
                    minecraft.world.id = %world,
                    exception.message = %e,
                    "the plugin values were not saved"
                );
                failed.push(format!("the plugin values of {world}"));
                self.worlds.keep_changed_values(world);
            }
        }
        self.save_failed(failed.len() as u64);
        failed
    }
}
