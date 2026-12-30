//! A spatial grid over the entities of one world
//! ([ADR-0164](../../../../docs/adr/ADR-0164-spatial-grid-and-tracking.md)).
//!
//! The grid holds points: the position of each entity, by ID. It is not a
//! second entity model; the store owns the entities, and the owner of the
//! grid feeds it their positions. One grid serves one world.
//!
//! Queries give the same answer in every run: results are in entity-ID order
//! and [`SpatialGrid::nearest`] breaks a tie with the lower ID. All tests are
//! on the position point, not on a bounding box.
//!
//! ponytail: a caller that wants vanilla's box intersection widens the box by
//! the largest half width it cares about and tests the boxes itself; store a
//! size per entry when collisions need the grid to do it.

mod columns;
mod query;

use std::collections::BTreeMap;

use crate::kernel::store::EntityId;

pub(crate) use columns::Columns;

/// Blocks along each edge of a cell, the size of a chunk section.
const CELL_BLOCKS: f64 = 16.0;

/// A cell, as x, z and y: the order keeps each column of cells together.
type Cell = [i32; 3];

/// The cell that holds a finite position.
#[allow(
    clippy::cast_possible_truncation,
    reason = "the value is clamped to the range of i32 first"
)]
fn cell(position: [f64; 3]) -> Cell {
    let at = |v: f64| {
        (v / CELL_BLOCKS)
            .floor()
            .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
    };
    let [x, y, z] = position;
    [at(x), at(z), at(y)]
}

/// The positions of the entities of one world, in cells of 16 blocks.
#[derive(Debug, Default, Clone)]
pub struct SpatialGrid {
    /// The entries of each cell that has any, in no fixed order.
    cells: BTreeMap<Cell, Vec<(EntityId, [f64; 3])>>,
    /// The cell of each entity and its index there.
    slots: BTreeMap<EntityId, (Cell, usize)>,
}

impl SpatialGrid {
    /// An empty grid.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many entities the grid holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Whether the grid holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// The position of an entity.
    #[must_use]
    pub fn position(&self, id: EntityId) -> Option<[f64; 3]> {
        let (at, index) = self.slots.get(&id)?;
        self.cells.get(at)?.get(*index).map(|e| e.1)
    }

    /// Adds an entity or moves it. A position that is not finite has no cell:
    /// it takes the entity out of the grid.
    pub fn set(&mut self, id: EntityId, position: [f64; 3]) {
        if !position.iter().all(|v| v.is_finite()) {
            self.remove(id);
            return;
        }
        let to = cell(position);
        if let Some(&(from, index)) = self.slots.get(&id) {
            if from == to {
                if let Some(entry) = self.cells.get_mut(&from).and_then(|c| c.get_mut(index)) {
                    entry.1 = position;
                }
                return;
            }
            self.take(from, index);
        }
        let entries = self.cells.entry(to).or_default();
        self.slots.insert(id, (to, entries.len()));
        entries.push((id, position));
    }

    /// Removes an entity. Returns whether the grid held it.
    pub fn remove(&mut self, id: EntityId) -> bool {
        let Some((at, index)) = self.slots.remove(&id) else {
            return false;
        };
        self.take(at, index);
        true
    }

    /// Takes the entry at `index` out of a cell, in constant time.
    fn take(&mut self, at: Cell, index: usize) {
        let Some(entries) = self.cells.get_mut(&at) else {
            return;
        };
        if index < entries.len() {
            entries.swap_remove(index);
        }
        if let Some(moved) = entries.get(index) {
            self.slots.insert(moved.0, (at, index));
        }
        if entries.is_empty() {
            self.cells.remove(&at);
        }
    }
}
