//! What plugins read of the directory of worlds and players.

use crate::plugin::contracts::Handle;

use super::{WorldRow, Worlds};
use crate::kernel::handles::Target;

impl Worlds {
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
            Target::World(w) => Err(w.to_string()),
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
