//! The spatial grid of each world.

use std::collections::BTreeMap;

use crate::kernel::grid::SpatialGrid;
use crate::kernel::store::EntityId;

/// The grids, and which of them holds each entity.
#[derive(Debug, Default)]
pub(crate) struct Grids {
    of: BTreeMap<String, SpatialGrid>,
    at: BTreeMap<EntityId, String>,
}

impl Grids {
    /// Puts an entity in the grid of its world, taking it out of the one it left.
    pub(crate) fn set(&mut self, id: EntityId, world: &str, position: [f64; 3]) {
        if self.at.get(&id).is_none_or(|at| at != world) {
            self.remove(id);
            self.at.insert(id, world.to_owned());
        }
        self.of
            .entry(world.to_owned())
            .or_default()
            .set(id, position);
    }

    fn remove(&mut self, id: EntityId) {
        let Some(world) = self.at.remove(&id) else {
            return;
        };
        if let Some(grid) = self.of.get_mut(&world) {
            grid.remove(id);
            if grid.is_empty() {
                self.of.remove(&world);
            }
        }
    }

    /// Drops every entity that `keep` does not name.
    pub(crate) fn retain(&mut self, keep: impl Fn(EntityId) -> bool) {
        let gone: Vec<EntityId> = self.at.keys().copied().filter(|&e| !keep(e)).collect();
        for id in gone {
            self.remove(id);
        }
    }

    /// The grid of a world.
    #[allow(
        dead_code,
        reason = "the queries of hits, sensors and hoppers come with their milestones"
    )]
    pub(crate) fn of(&self, world: &str) -> Option<&SpatialGrid> {
        self.of.get(world)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entity_moves_from_the_grid_of_one_world_to_another() {
        let mut grids = Grids::default();
        let id = EntityId(1);
        grids.set(id, "a", [0.0; 3]);
        grids.set(id, "b", [500.0, 0.0, 0.0]);
        assert!(grids.of("a").is_none());
        let grid = grids.of("b");
        assert_eq!(grid.and_then(|g| g.position(id)), Some([500.0, 0.0, 0.0]));
        grids.retain(|_| false);
        assert!(grids.of("b").is_none());
    }
}
