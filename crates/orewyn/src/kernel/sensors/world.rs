//! The living entities of one world, in a grid, as the sensors of a tick see them.

use std::collections::BTreeMap;

use uuid::Uuid;

use super::rules::Looks;
use crate::kernel::grid::SpatialGrid;
use crate::kernel::store::EntityId;
use crate::kernel::worlds::EntityKey;
use crate::model::GameMode;

/// One living entity, or a player.
#[derive(Debug)]
pub(super) struct Living {
    pub uuid: Uuid,
    pub kind: &'static str,
    pub owner: Option<EntityKey>,
    pub feet: [f64; 3],
    pub width: f64,
    pub height: f64,
    pub eyes: f64,
    /// The game mode of a player.
    pub mode: Option<GameMode>,
    /// A player on the death screen, who stays where they died.
    pub dead: bool,
    pub looks: Looks,
}

impl Living {
    pub(super) fn eye(&self) -> [f64; 3] {
        let [x, y, z] = self.feet;
        [x, y + self.eyes, z]
    }

    /// Whether its box and the box of `mob`, widened by `by`, share volume.
    pub(super) fn touches(&self, mob: &Living, by: f64) -> bool {
        let apart = f64::midpoint(self.width, mob.width) + by;
        let [x, y, z] = self.feet;
        let [mx, my, mz] = mob.feet;
        (x - mx).abs() < apart
            && (z - mz).abs() < apart
            && y < my + mob.height + by
            && y + self.height > my - by
    }
}

/// The living entities of one world.
///
/// `ponytail:` built anew in each tick that asks, in one pass over the entities. Upgrade
/// path: the grids of the regions, once they hold sizes.
#[derive(Debug, Default)]
pub(super) struct Crowd {
    grid: SpatialGrid,
    all: BTreeMap<EntityId, Living>,
    widest: f64,
    tallest: f64,
}

impl Crowd {
    pub(super) fn add(&mut self, id: EntityId, one: Living) {
        self.grid.set(id, one.feet);
        self.widest = self.widest.max(one.width);
        self.tallest = self.tallest.max(one.height);
        self.all.insert(id, one);
    }

    pub(super) fn get(&self, id: EntityId) -> Option<&Living> {
        self.all.get(&id)
    }

    /// Those whose box is in the box of `mob` widened by `by`, or whose feet are within
    /// `by` of its feet, the mob left out.
    pub(super) fn around(&self, id: EntityId, mob: &Living, by: f64) -> Vec<&Living> {
        let side = by + f64::midpoint(mob.width, self.widest);
        let [x, y, z] = mob.feet;
        let above = by + mob.height;
        let mut ids = Vec::new();
        self.grid.within_box(
            [x - side, y - by - self.tallest, z - side],
            [x + side, y + above, z + side],
            &mut ids,
        );
        ids.iter()
            .filter(|&&other| other != id)
            .filter_map(|other| self.all.get(other))
            .collect()
    }
}
