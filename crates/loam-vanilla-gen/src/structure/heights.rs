//! Terrain heights before any chunk exists (`getFirstFreeHeight` and `getBaseColumn`),
//! with the columns asked for last kept.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::data::DataError;
use crate::terrain::{Cell, NoiseColumn, TerrainGenerator};

/// Columns kept before the cache is dropped.
const CACHED_COLUMNS: usize = 4096;

/// Which blocks a height counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// `WORLD_SURFACE_WG`: anything but air.
    World,
    /// `OCEAN_FLOOR_WG`: solid blocks.
    OceanFloor,
}

/// The base columns of one world.
#[derive(Default)]
pub struct Heights {
    columns: RefCell<BTreeMap<(i32, i32), Rc<NoiseColumn>>>,
}

impl Heights {
    /// The base column at `(x, z)`.
    ///
    /// # Errors
    /// When the terrain data is malformed.
    pub fn column(
        &self,
        terrain: &TerrainGenerator,
        x: i32,
        z: i32,
    ) -> Result<Rc<NoiseColumn>, DataError> {
        if let Some(c) = self.columns.borrow().get(&(x, z)) {
            return Ok(Rc::clone(c));
        }
        let column = Rc::new(terrain.base_column(x, z)?);
        let mut columns = self.columns.borrow_mut();
        if columns.len() >= CACHED_COLUMNS {
            columns.clear();
        }
        columns.insert((x, z), Rc::clone(&column));
        Ok(column)
    }

    /// `getFirstFreeHeight`: the Y above the highest block that `surface` counts.
    ///
    /// # Errors
    /// When the terrain data is malformed.
    pub fn first_free(
        &self,
        terrain: &TerrainGenerator,
        x: i32,
        z: i32,
        surface: Surface,
    ) -> Result<i32, DataError> {
        let column = self.column(terrain, x, z)?;
        Ok(match surface {
            Surface::World => column.top_block_y() + 1,
            Surface::OceanFloor => column
                .cells
                .iter()
                .rposition(|c| *c == Cell::Solid)
                .map_or(column.min_block_y, |i| column.block_y(i) + 1),
        })
    }
}
