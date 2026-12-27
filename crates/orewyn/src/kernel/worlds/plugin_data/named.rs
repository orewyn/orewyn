//! The entities that a plugin names by UUID, which are those that no plugin spawned, such
//! as a zombie of the spawn cycle or a placed armour stand
//! ([ADR-0471](../../../../../../docs/adr/ADR-0471-entities-are-named-by-uuid-for-stored-data.md)).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use uuid::Uuid;

use super::super::table::{Table, Writer};
use super::super::{Worlds, lock_err};
use crate::plugin::contracts::Handle;

/// What each entity of a world holds, by its world and UUID.
pub(crate) type NamedValues = imbl::OrdMap<(String, Uuid), Arc<[u8]>>;

/// The tags of each player and entity that has one, sorted.
pub(crate) type NamedTags = imbl::OrdMap<Uuid, Arc<[String]>>;

/// What plugins read of entities that they name by UUID, published by the kernel while a
/// plugin may ask.
#[derive(Debug, Default)]
pub(crate) struct NamedEntities {
    pub(in super::super) wanted: AtomicBool,
    pub(in super::super) values: Table<NamedValues>,
    /// Published whether wanted or not: only what changes costs anything.
    pub(in super::super) tags: Table<NamedTags>,
}

impl Worlds {
    /// Says that a plugin imports the calls, so the kernel publishes the values from now on.
    pub(crate) fn want_named_entities(&self) {
        self.named.wanted.store(true, Ordering::Relaxed);
    }

    pub(crate) fn wants_named_entities(&self) -> bool {
        self.named.wanted.load(Ordering::Relaxed)
    }

    /// Changes what plugins read of the values of the entities.
    pub(crate) fn update_named_entities(&self, change: impl FnOnce(&mut Writer<'_, NamedValues>)) {
        if let Ok(mut held) = self.named.values.write() {
            change(&mut held);
        }
    }

    /// Changes what plugins read of the tags.
    pub(crate) fn update_named_tags(&self, change: impl FnOnce(&mut Writer<'_, NamedTags>)) {
        if let Ok(mut held) = self.named.tags.write() {
            change(&mut held);
        }
    }

    /// The tags of the player or entity with a UUID, as the last tick left them.
    ///
    /// # Errors
    ///
    /// A poisoned lock.
    pub(crate) fn named_tags(&self, uuid: Uuid) -> Result<Vec<String>, String> {
        let tags = self.named.tags.read().map_err(|_| lock_err())?;
        Ok(tags.get(&uuid).map(|t| t.to_vec()).unwrap_or_default())
    }

    /// The world and UUID that name an entity, and what it held after the last tick.
    pub(super) fn named_entity(
        &self,
        world: Handle,
        uuid: Uuid,
    ) -> Result<((String, Uuid), Vec<u8>), String> {
        let name = (self.known(world)?, uuid);
        let values = self.named.values.read().map_err(|_| lock_err())?;
        let held = values.get(&name).map(|v| v.to_vec());
        let held = held.ok_or_else(|| format!("no entity {uuid} in this world"))?;
        Ok((name, held))
    }
}
