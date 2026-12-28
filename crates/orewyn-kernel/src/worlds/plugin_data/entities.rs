//! The values that plugins store on entities
//! ([ADR-0447](../../../../../docs/adr/ADR-0447-data-that-plugins-store-on-entities.md)).

use orewyn_shared::world::plugin_data;

use uuid::Uuid;

use super::super::flight::Owner;
use super::super::share::Limit;
use super::super::{EntityKey, Op, Sender, Worlds, lock_err};
use orewyn_contracts::contracts::Handle;

/// An entity as a write names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntityTarget {
    /// One that a plugin spawned, by that plugin and its number.
    Owned(EntityKey),
    /// Any one, by its world and UUID.
    Named(String, Uuid),
}

/// One value to store on an entity, as it waits for the end of the tick.
#[derive(Debug)]
pub struct EntityWrite {
    /// The entity.
    pub target: EntityTarget,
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
        let held = view.values.clone();
        drop(views);
        let owner = Owner::Entity(EntityTarget::Owned(key));
        Ok(self.flight.load().over(&owner, held))
    }

    /// The values of an entity by its UUID, as the last tick left them.
    ///
    /// # Errors
    ///
    /// A handle that is no world, or no such entity.
    pub fn named_entity_data(&self, world: Handle, uuid: Uuid) -> Result<Vec<u8>, String> {
        let ((world, uuid), held) = self.named_entity(world, uuid)?;
        let owner = Owner::Entity(EntityTarget::Named(world, uuid));
        Ok(self.flight.load().over(&owner, held))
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
        let exists = self.queue.lock().map_err(|_| lock_err())?;
        if !exists.entities.kinds.contains_key(&target) {
            return Err(missing(of));
        }
        drop(exists);
        let held = held.unwrap_or_default();
        self.queue_entity_data(by, EntityTarget::Owned(target), held, key, entry)
    }

    /// As [`Worlds::set_entity_plugin_data`], for an entity named by its UUID.
    ///
    /// # Errors
    ///
    /// As [`Worlds::set_entity_plugin_data`].
    pub fn set_named_entity_data(
        &self,
        by: &Sender<'_>,
        world: Handle,
        uuid: Uuid,
        key: &str,
        entry: &[u8],
    ) -> Result<(), String> {
        let ((world, uuid), held) = self.named_entity(world, uuid)?;
        self.queue_entity_data(by, EntityTarget::Named(world, uuid), held, key, entry)
    }

    /// Checks a write against what `target` holds after the writes before it, and queues it.
    fn queue_entity_data(
        &self,
        by: &Sender<'_>,
        target: EntityTarget,
        held: Vec<u8>,
        key: &str,
        entry: &[u8],
    ) -> Result<(), String> {
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        q.share.write_room(by.plugin, entry.len())?;
        let flight = self.flight.load();
        let owner = Owner::Entity(target.clone());
        let now = q.data.entities.entry(target.clone());
        let now = now.or_insert_with(|| flight.over(&owner, held));
        let value = plugin_data::checked(now, by.plugin, key, entry)?;
        *now = plugin_data::with(now, key, value)?;
        q.share.record(by.plugin, Limit::Data, 1, entry.len());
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
