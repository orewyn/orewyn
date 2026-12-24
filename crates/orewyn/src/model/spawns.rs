//! The spawn points that commands move.

use std::collections::BTreeMap;

use crate::model::world::WorldInfo;

/// Spawn points that a command moved, shared by the kernel, which sets them,
/// and the edge, which shows them to a joining player.
#[derive(Debug, Clone, Default)]
pub struct Spawns(std::sync::Arc<std::sync::RwLock<Points>>);

type Points = BTreeMap<String, (f64, f64, f64)>;

impl Spawns {
    /// Moves the spawn point of a world.
    pub fn set(&self, world: &str, spawn: (f64, f64, f64)) {
        let mut map = self
            .0
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.insert(world.to_owned(), spawn);
    }

    /// The world with the spawn point it has now.
    #[must_use]
    pub fn apply(&self, world: &WorldInfo) -> WorldInfo {
        let map = self
            .0
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let spawn = map.get(&world.id).copied().unwrap_or(world.spawn);
        WorldInfo {
            id: world.id.clone(),
            spawn,
        }
    }
}
