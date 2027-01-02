//! The entities near a place, by section, so that a box query does not read the whole world
//! ([ADR-1639](../../../../../docs/adr/ADR-1639-entities-indexed-by-section.md)).

use std::collections::BTreeSet;

use orewyn_shared::world::physics::Aabb;

use super::{Entity, Table};
use crate::kernel::entities::wounds::mob_size;
use crate::kernel::entities::{living_size, target_size};
use crate::kernel::grid::{Columns, SpatialGrid};
use crate::kernel::store::EntityId;

/// The width and height that every entity is taken to have at least: a player's, which is
/// what an explosion takes what it does not know for. Items and orbs are smaller.
const LEAST: (f64, f64) = (0.6, 1.8);
/// How far a box in the grid may reach from its position, sideways and up. A query looks
/// this much further.
const HALF_WIDTH: f64 = 2.0;
const HEIGHT: f64 = 4.0;

/// Where the entities of a table are.
#[derive(Debug, Default)]
pub(super) struct Sections {
    grid: SpatialGrid,
    /// Those too large for the margins above, which every query looks at.
    ///
    /// `ponytail:` dragons, giants and large slimes are few. Upgrade path: a cell for each
    /// section that a box overlaps.
    large: BTreeSet<EntityId>,
}

impl Sections {
    /// Notes where `entity` is now; `None` for one that is gone.
    pub(super) fn set(&mut self, id: EntityId, entity: Option<&Entity>) {
        let large = entity.is_some_and(|e| {
            let (half, height) = widest(e);
            half > HALF_WIDTH || height > HEIGHT
        });
        if large {
            self.large.insert(id);
        } else {
            self.large.remove(&id);
        }
        match entity {
            Some(e) if !large => self.grid.set(id, e.position),
            _ => {
                self.grid.remove(id);
            }
        }
    }

    /// Those that may touch `area`, and more, in the order of their IDs.
    fn around(&self, area: &Aabb) -> Vec<EntityId> {
        let [x, y, z] = <[f64; 3]>::from(area.min);
        let min = [x - HALF_WIDTH, y - HEIGHT, z - HALF_WIDTH];
        let [x, y, z] = <[f64; 3]>::from(area.max);
        let max = [x + HALF_WIDTH, y, z + HALF_WIDTH];
        let mut ids: Vec<EntityId> = self.large.iter().copied().collect();
        self.grid.visit_box(min, max, |id, _| ids.push(id));
        ids.sort_unstable();
        ids
    }

    /// Those in one of `columns`, and every large one, in the order of their IDs.
    fn in_columns(&self, columns: &Columns) -> Vec<EntityId> {
        let mut ids: Vec<EntityId> = self.large.iter().copied().collect();
        self.grid.visit_columns(columns, |id| ids.push(id));
        ids.sort_unstable();
        ids
    }
}

/// Half the width and the height of the box that an entity has now, of the walker's or the
/// one that is hit the larger.
fn reach(entity: &Entity) -> (f64, f64) {
    reach_of(entity, mob_size(entity))
}

/// [`reach`] of an entity whose [`mob_size`] is `hit`.
fn reach_of(entity: &Entity, hit: Option<(f64, f64)>) -> (f64, f64) {
    let walker = entity.living.as_ref().map(|m| {
        let [height, ..] = m.build.heights;
        (f64::from(m.build.width), f64::from(height))
    });
    let (width, height) = larger([walker, hit], LEAST);
    (width / 2.0, height)
}

/// The largest width and the largest height of `sizes` and `least`.
fn larger(sizes: [Option<(f64, f64)>; 2], least: (f64, f64)) -> (f64, f64) {
    let sizes = sizes.into_iter().flatten();
    sizes.fold(least, |a, b| (a.0.max(b.0), a.1.max(b.1)))
}

/// As [`reach`], for every box that a step takes `entity` to have: also that of its grown
/// type, the one it spawned with and the one that a ray hits. It runs for each entity that
/// moved, so it looks up a size once.
fn widest(entity: &Entity) -> (f64, f64) {
    let hit = mob_size(entity);
    let (half, height) = reach_of(entity, hit);
    let kind = || entity.kind.info().map(|k| k.name);
    let other = match hit {
        // `ponytail:` the lid of an open shulker may reach below its feet. Upgrade path: a
        // box in place of a size.
        Some(_) if entity.peek().is_some_and(|peek| peek > 0) => {
            return (f64::INFINITY, f64::INFINITY);
        }
        // Only a young mob is smaller than its type.
        Some(_) if entity.life.is_baby() => kind()
            .and_then(living_size)
            .map(|(width, height, _)| (width.into(), height.into())),
        None if entity.loose.is_none() => kind().and_then(|k| target_size(k, entity)),
        _ => None,
    };
    let natural = entity.natural.map(|n| (n.width, n.height));
    let (width, height) = larger([other, natural], (half * 2.0, height));
    (width / 2.0, height)
}

/// Whether the box of `entity` of half the width and the height `size` touches `area`, edges
/// included.
fn touches(entity: &Entity, (half, height): (f64, f64), area: &Aabb) -> bool {
    let [x, y, z] = entity.position;
    let min = [x - half, y, z - half];
    let max = [x + half, y + height, z + half];
    let [low, high] = [area.min, area.max].map(<[f64; 3]>::from);
    (0..3).all(|a| min[a] <= high[a] && max[a] >= low[a])
}

impl Table {
    /// The entities that may touch `area`, in the order of their IDs: every one whose box
    /// does, and no more than boxes of the size that [`reach`] gives. The caller tests
    /// the box that it means.
    pub(crate) fn near(&mut self, area: &Aabb) -> Vec<EntityId> {
        self.refresh();
        let mut ids = self.sections.around(area);
        ids.retain(|id| {
            self.rows
                .get(id)
                .is_some_and(|e| touches(e, reach(e), area))
        });
        debug_assert!(
            ids == self.read_near(area),
            "the sections are behind the entities"
        );
        ids
    }

    /// The entities near `area`, in the order of their IDs: each one of which any box that a
    /// step takes it to have touches `area`, and others around. For a caller that tests a
    /// box of its own, such as that of a grown mob for a baby.
    pub(crate) fn close(&mut self, area: &Aabb) -> Vec<EntityId> {
        self.refresh();
        let ids = self.sections.around(area);
        debug_assert!(
            self.rows
                .iter()
                .filter(|(_, e)| touches(e, widest(e), area))
                .all(|(id, _)| ids.binary_search(id).is_ok()),
            "the sections are behind the entities"
        );
        ids
    }

    /// The entities of the columns of blocks `columns`, and some large ones beyond them, in
    /// the order of their IDs. It reads only what is there.
    pub(crate) fn in_columns(&mut self, columns: &Columns) -> Vec<EntityId> {
        self.refresh();
        self.sections.in_columns(columns)
    }

    /// As [`Table::in_columns`], for a caller that may not change the table: it adds those
    /// handed out since the index was last right, wherever they are.
    pub(crate) fn peek_columns(&self, columns: &Columns) -> Vec<EntityId> {
        if self.all_dirty {
            return self.rows.keys().copied().collect();
        }
        let mut ids = self.sections.in_columns(columns);
        ids.extend(&self.dirty);
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// The answer of [`Table::near`] from a read of every entity.
    pub(super) fn read_near(&self, area: &Aabb) -> Vec<EntityId> {
        let near = self.rows.iter().filter(|(_, e)| touches(e, reach(e), area));
        near.map(|(&id, _)| id).collect()
    }
}
