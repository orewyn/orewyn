//! The values that plugins store on entities of plugins
//! ([ADR i1034](../../../../../../docs/adr/i1034-data-that-plugins-store-on-entities.md)).

use orewyn_shared::world::plugin_data;

use super::super::{EntityKey, Op, Sender, Worlds, lock_err};
use crate::plugin::contracts::Handle;

/// One value to store on an entity, as it waits for the end of the tick.
#[derive(Debug)]
pub struct EntityWrite {
    /// The entity, by the plugin that spawned it.
    pub target: EntityKey,
    /// The plugin that asks.
    pub plugin: String,
    /// The key.
    pub key: String,
    /// The entry as asked; empty removes the key.
    pub entry: Vec<u8>,
}

fn missing((plugin, number): &(String, u32)) -> String {
    format!("no entity {number} of {plugin} in this world")
}

impl Worlds {
    fn target(&self, world: Handle, (plugin, number): &(String, u32)) -> Result<EntityKey, String> {
        Ok(EntityKey {
            plugin: plugin.clone(),
            world: self.known(world)?,
            number: *number,
        })
    }

    /// The values of the entity that a plugin spawned with a number, as the last tick left
    /// them. `of` is that plugin and the number.
    ///
    /// # Errors
    ///
    /// A handle that is no world, or no such entity.
    pub fn entity_plugin_data(&self, world: Handle, of: &(String, u32)) -> Result<Vec<u8>, String> {
        let key = self.target(world, of)?;
        let views = self.entity_views.read().map_err(|_| lock_err())?;
        let view = views.get(&key).ok_or_else(|| missing(of))?;
        Ok(view.values.clone())
    }

    /// Asks to set or remove one key of an entity of a plugin at the end of the tick.
    ///
    /// # Errors
    ///
    /// As [`plugin_data::checked`], no such entity, or a limit that is passed.
    pub fn set_entity_plugin_data(
        &self,
        by: &Sender<'_>,
        world: Handle,
        of: &(String, u32),
        key: &str,
        entry: &[u8],
    ) -> Result<(), String> {
        let target = self.target(world, of)?;
        let held = {
            let views = self.entity_views.read().map_err(|_| lock_err())?;
            views.get(&target).map(|v| v.values.clone())
        };
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        if !q.entities.contains_key(&target) {
            return Err(missing(of));
        }
        let used = q.data.spend(by.plugin, entry.len())?;
        let now = q.data.entities.entry(target.clone());
        let now = now.or_insert_with(|| held.unwrap_or_default());
        let value = plugin_data::checked(now, by.plugin, key, entry)?;
        *now = plugin_data::with(now, key, value)?;
        q.data.record(by.plugin, used);
        let write = EntityWrite {
            target,
            plugin: by.plugin.to_owned(),
            key: key.to_owned(),
            entry: entry.to_vec(),
        };
        Self::push_locked(&mut q, by, Op::EntityData(write));
        Ok(())
    }
}
