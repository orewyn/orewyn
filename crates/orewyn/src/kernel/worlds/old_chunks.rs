//! The storage of each world, which `host:old-chunks` reads old chunks of.

use std::collections::BTreeMap;
use std::sync::{Arc, PoisonError, RwLock};

use orewyn_shared::world::provider::OldChunks;

use super::Worlds;

/// The storage of each world, by world ID.
#[derive(Default)]
pub(super) struct Storages(RwLock<BTreeMap<String, Arc<dyn OldChunks>>>);

impl std::fmt::Debug for Storages {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Storages")
    }
}

impl Worlds {
    /// Gives the storage of `world`.
    pub(crate) fn set_old_chunks(&self, world: &str, storage: Arc<dyn OldChunks>) {
        self.old_chunks
            .0
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(world.to_owned(), storage);
    }

    /// The storage of `world`, if it has one.
    pub(crate) fn old_chunks(&self, world: &str) -> Option<Arc<dyn OldChunks>> {
        self.old_chunks
            .0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(world)
            .cloned()
    }
}
