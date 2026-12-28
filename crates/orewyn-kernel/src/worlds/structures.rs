//! The generator of each world, for the structure search of `host:structures`.

use std::sync::Arc;

use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::provider::{WorldCtx, WorldGenerator};

use super::Worlds;

/// A world that can be searched: its generator and what the generator is asked with.
#[derive(Clone)]
pub struct Searchable {
    /// `orewyn:world-gen/api`.
    pub generator: Arc<dyn WorldGenerator>,
    /// The world ID, seed and `structures` key.
    pub ctx: WorldCtx,
}

impl std::fmt::Debug for Searchable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Searchable")
            .field("ctx", &self.ctx)
            .finish_non_exhaustive()
    }
}

impl Worlds {
    /// Publishes the generator of a world that has one.
    pub(crate) fn publish_generator(&self, searchable: Searchable) {
        if let Ok(mut all) = self.searchable.write() {
            all.insert(searchable.ctx.world.clone(), searchable);
        }
    }

    /// Forgets the generator of a world that unloaded.
    pub(crate) fn drop_generator(&self, world: &str) {
        if let Ok(mut all) = self.searchable.write() {
            all.remove(world);
        }
    }

    /// The generator of the world that a handle names.
    ///
    /// # Errors
    ///
    /// A handle that is no world, or a world without a generator.
    pub fn searchable(&self, world: Handle) -> Result<Searchable, String> {
        let id = self.known(world)?;
        let all = self.searchable.read().map_err(|_| super::lock_err())?;
        all.get(&id)
            .cloned()
            .ok_or_else(|| format!("world `{id}` has no generator"))
    }
}
