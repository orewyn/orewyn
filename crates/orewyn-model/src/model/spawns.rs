//! The spawn points that commands move.

use std::collections::BTreeMap;

use crate::model::WorldInfo;

/// Spawn points that a command moved, shared by the kernel, which sets them,
/// and the edge, which shows them to a joining player.
#[derive(Debug, Clone, Default)]
pub struct Spawns(std::sync::Arc<std::sync::RwLock<Points>>);

type Points = BTreeMap<String, ((f64, f64, f64), [f32; 2])>;

impl Spawns {
    /// Moves the spawn point of a world.
    pub fn set(&self, world: &str, spawn: (f64, f64, f64), rotation: [f32; 2]) {
        let mut map = self
            .0
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.insert(world.to_owned(), (spawn, rotation));
    }

    /// The world with the spawn point it has now.
    #[must_use]
    pub fn apply(&self, world: &WorldInfo) -> WorldInfo {
        let map = self
            .0
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let moved = map.get(&world.id).copied();
        let (spawn, rotation) = moved.unwrap_or((world.spawn, world.rotation));
        WorldInfo {
            id: world.id.clone(),
            spawn,
            rotation,
        }
    }
}
