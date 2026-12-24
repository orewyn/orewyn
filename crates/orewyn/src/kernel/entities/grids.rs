//! The spatial grid of each region.

use std::collections::BTreeMap;

use crate::model::RegionKey;

use crate::kernel::grid::SpatialGrid;
use crate::kernel::store::EntityId;

/// The world and the region of a grid. An entity that is in no region, because no player keeps
/// its chunk active, is in the grid of `None`.
type Key = (String, Option<RegionKey>);

/// The grids, and which of them holds each entity.
#[derive(Debug, Default)]
pub(crate) struct Grids {
    of: BTreeMap<Key, SpatialGrid>,
    at: BTreeMap<EntityId, Key>,
}

impl Grids {
    /// Puts an entity in the grid of its region, taking it out of the one it left.
    pub(crate) fn set(&mut self, id: EntityId, key: Key, position: [f64; 3]) {
        if self.at.get(&id) != Some(&key) {
            self.remove(id);
            self.at.insert(id, key.clone());
        }
        self.of.entry(key).or_default().set(id, position);
    }

    fn remove(&mut self, id: EntityId) {
        let Some(key) = self.at.remove(&id) else {
            return;
        };
        if let Some(grid) = self.of.get_mut(&key) {
            grid.remove(id);
            if grid.is_empty() {
                self.of.remove(&key);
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

    /// The grid of a region.
    #[allow(
        dead_code,
        reason = "the queries of hits, sensors and hoppers come with their milestones"
    )]
    pub(crate) fn of(&self, world: &str, region: Option<RegionKey>) -> Option<&SpatialGrid> {
        self.of.get(&(world.to_owned(), region))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entity_moves_from_the_grid_of_one_region_to_another() {
        let mut grids = Grids::default();
        let id = EntityId(1);
        let key = |n| ("w".to_owned(), Some(RegionKey(n)));
        grids.set(id, key(1), [0.0; 3]);
        grids.set(id, key(2), [500.0, 0.0, 0.0]);
        assert!(grids.of("w", Some(RegionKey(1))).is_none());
        let grid = grids.of("w", Some(RegionKey(2)));
        assert_eq!(grid.and_then(|g| g.position(id)), Some([500.0, 0.0, 0.0]));
        grids.retain(|_| false);
        assert!(grids.of("w", Some(RegionKey(2))).is_none());
    }
}
