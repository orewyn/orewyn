//! The entities that a plugin names by UUID, which are those that no plugin spawned, such
//! as a zombie of the spawn cycle or a placed armour stand
//! ([ADR i1140](../../../../../../docs/adr/i1140-entities-are-named-by-uuid-for-stored-data.md)).

use std::collections::BTreeMap;
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};

use uuid::Uuid;

use super::super::{Worlds, lock_err};
use crate::plugin::contracts::Handle;

/// What each entity of a world holds, by its world and UUID.
pub(crate) type NamedValues = BTreeMap<(String, Uuid), Vec<u8>>;

/// What plugins read of entities that they name by UUID, published by the kernel while a
/// plugin may ask.
#[derive(Debug, Default)]
pub(crate) struct NamedEntities {
    wanted: AtomicBool,
    values: RwLock<NamedValues>,
}

impl Worlds {
    /// Says that a plugin imports the calls, so the kernel publishes the values from now on.
    pub(crate) fn want_named_entities(&self) {
        self.named.wanted.store(true, Ordering::Relaxed);
    }

    pub(crate) fn wants_named_entities(&self) -> bool {
        self.named.wanted.load(Ordering::Relaxed)
    }

    /// Replaces the values of every entity.
    pub(crate) fn publish_named_entities(&self, values: NamedValues) {
        if let Ok(mut held) = self.named.values.write() {
            *held = values;
        }
    }

    /// Adds an entity that appeared in this tick, so that the plugins that hear of it can
    /// name it before the kernel publishes again.
    pub(crate) fn publish_named_entity(&self, name: (String, Uuid), values: Vec<u8>) {
        if let Ok(mut held) = self.named.values.write() {
            held.insert(name, values);
        }
    }

    /// The world and UUID that name an entity, and what it held after the last tick.
    pub(super) fn named_entity(
        &self,
        world: Handle,
        uuid: Uuid,
    ) -> Result<((String, Uuid), Vec<u8>), String> {
        let name = (self.known(world)?, uuid);
        let values = self.named.values.read().map_err(|_| lock_err())?;
        let held = values.get(&name).cloned();
        let held = held.ok_or_else(|| format!("no entity {uuid} in this world"))?;
        Ok((name, held))
    }
}
