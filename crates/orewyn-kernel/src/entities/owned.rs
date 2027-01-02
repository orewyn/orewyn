//! Those that plugins spawned, by their names for them, kept by the world of the name.

use std::collections::BTreeMap;

use crate::kernel::split::{Part, Split};
use crate::kernel::store::EntityId;
use crate::kernel::worlds::EntityKey;

/// The entities of plugins, by the world of each name.
#[derive(Debug, Default)]
pub(crate) struct Owned(BTreeMap<String, BTreeMap<EntityKey, EntityId>>);

impl Owned {
    pub(crate) fn get(&self, key: &EntityKey) -> Option<&EntityId> {
        self.0.get(&key.world)?.get(key)
    }

    pub(crate) fn insert(&mut self, key: EntityKey, id: EntityId) {
        self.0.entry(key.world.clone()).or_default().insert(key, id);
    }

    pub(crate) fn remove(&mut self, key: &EntityKey) {
        if let Some(world) = self.0.get_mut(&key.world) {
            world.remove(key);
            if world.is_empty() {
                self.0.remove(&key.world);
            }
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&EntityKey, &EntityId)> {
        self.0.values().flatten()
    }

    pub(crate) fn values(&self) -> impl Iterator<Item = &EntityId> {
        self.0.values().flat_map(BTreeMap::values)
    }
}

impl Split for Owned {
    fn split(&mut self, part: &Part) -> Self {
        Self(self.0.split(part))
    }

    fn join(&mut self, other: Self) {
        self.0.join(other.0);
    }
}
