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

    /// The world and region key of the player that a handle names, as of
    /// the start of this tick. `None` for a world handle, a stale handle,
    /// or a player who is in no region.
    #[must_use]
    pub fn region_of(&self, handle: Handle) -> Option<(String, u64)> {
        match self.handles.target(handle)? {
            Target::Entity(e) => self.dir.read().ok()?.player_region.get(&e).cloned(),
            Target::World(_) => None,
        }
    }

    /// The world ID that a handle belongs to: a world handle's own world, or
    /// the current world of a player handle.
    #[must_use]
    pub fn world_of(&self, handle: Handle) -> Option<String> {
        self.with_world_of(handle, str::to_owned)
    }

    /// [`Worlds::world_of`] without the copy of the ID. `look` runs under a lock.
    pub(crate) fn with_world_of<R>(
        &self,
        handle: Handle,
        look: impl FnOnce(&str) -> R,
    ) -> Option<R> {
        let mut look = Some(look);
        let entity = self.handles.with_target(handle, |target| match target {
            Target::World(w) => Err(look.take().map(|look| look(w))),
            Target::Entity(e) => Ok(*e),
        })?;
        match entity {
            Err(of_world) => of_world,
            Ok(e) => {
                let dir = self.dir.read().ok()?;
                Some(look?(dir.player_world.get(&e)?))
            }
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
