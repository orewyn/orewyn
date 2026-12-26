//! What plugins read of the directory of worlds and players.

use crate::plugin::contracts::Handle;

use super::{WorldRow, Worlds};
use crate::kernel::handles::Target;

impl Worlds {
    /// Gives the names of the biomes, as the worlds are made.
    pub(crate) fn set_biome_names(&self, names: std::sync::Arc<[String]>) {
        // Given once.
        let _ = self.biomes.set(names);
    }

    /// The name of the biome with this ID in the registry.
    #[must_use]
    pub fn biome_name(&self, id: u32) -> Option<&str> {
        self.biomes.get()?.get(id as usize).map(String::as_str)
    }

    /// Every world ID, in order.
    #[must_use]
    pub fn list(&self) -> Vec<String> {
        self.dir
            .read()
            .map(|d| d.worlds.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// The row of a world by ID.
    #[must_use]
    pub fn row(&self, id: &str) -> Option<WorldRow> {
        self.dir.read().ok()?.worlds.get(id).cloned()
    }

    /// The row of a world by handle.
    #[must_use]
    pub fn row_of(&self, handle: Handle) -> Option<(String, WorldRow)> {
        let id = self.handles.resolve_world(handle)?;
        self.row(&id).map(|r| (id, r))
    }

    /// The world ID that a handle belongs to: a world handle's own world, or
    /// the current world of a player handle.
    #[must_use]
    pub fn world_of(&self, handle: Handle) -> Option<String> {
        let entity = self.handles.with_target(handle, |target| match target {
            Target::World(w) => Err(w.clone()),
            Target::Entity(e) => Ok(*e),
        })?;
        match entity {
            Err(world) => Some(world),
            Ok(e) => self.dir.read().ok()?.player_world.get(&e).cloned(),
        }
    }

    /// The players of the world that a world handle names.
    pub(crate) fn player_count(&self, handle: Handle) -> Option<u32> {
        let dir = self.dir.read().ok()?;
        self.handles
            .with_target(handle, |target| match target {
                Target::World(w) => dir.worlds.get(w).map(|r| r.players),
                Target::Entity(_) => None,
            })
            .flatten()
    }
}
