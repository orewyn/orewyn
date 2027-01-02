//! Sky light sources: the cells of each column that see the sky.
//!
//! Vanilla keeps for each column of a chunk the lowest y where light is 15 straight from the sky
//! (`ChunkSkyLightSources`). A column is open from the top down to the first block that has
//! dampening or whose shape closes the gap to the block above it. One mask holds a whole row of
//! columns, so a row costs one `and` unless it has face shapes.

use crate::vanilla::light::grid::{Grid, WIDTH};
use crate::vanilla::light::props::StateLight;
use crate::vanilla::light::scratch;

/// Direction indexes in the report.
const DOWN: usize = 0;

/// The cells that have full sky light.
pub struct Open {
    /// One mask for each row of the grid.
    pub cells: Vec<u64>,
    /// The lowest `y` with an open cell, if there is one.
    pub low: Option<usize>,
    /// The lowest `y` from which every cell upwards is open: one above the grid if none is.
    pub full: usize,
    /// The lowest `y` whose row was written.
    written: usize,
}

impl Drop for Open {
    fn drop(&mut self) {
        let dirty = self.written * WIDTH..self.cells.len();
        scratch::give(std::mem::take(&mut self.cells), dirty);
    }
}

/// Finds the open cells from the top down, and writes the masks of the layers on the way.
///
/// Like vanilla, a chunk section that holds only air resets the block above to air: a shape
/// that closes the gap at the bottom of the section above it is forgotten.
pub fn open_cells(grid: &mut Grid<'_>) -> Open {
    let mut open = Open {
        cells: scratch::take(grid.rows()),
        low: None,
        full: grid.top() + 1,
        written: grid.top() + 1,
    };
    let mut columns = grid.present;
    let air = grid.props.get(grid.props.air());
    for y in (1..=grid.top()).rev() {
        grid.ensure(y..=y);
        let layer = (y - 1) / 16;
        if layer >= 1 && layer <= grid.sections {
            lit(grid, air, &mut columns, y);
        }
        open.cells[y * WIDTH..(y + 1) * WIDTH].copy_from_slice(&columns);
        let whole = columns == grid.present;
        open.written = y;
        // Nothing opens again below a row where every column has closed.
        if columns.iter().all(|c| *c == 0) {
            break;
        }
        open.low = Some(y);
        if whole && open.full == y + 1 {
            open.full = y;
        }
    }
    open
}

/// Closes the columns of `columns` that do not stay open through the layer `y`: a block dampens
/// them or a face shape closes the gap to the block above.
fn lit(grid: &Grid<'_>, air: &StateLight, columns: &mut [u64; WIDTH], y: usize) {
    let first = y * WIDTH;
    let layer = (y - 1) / 16;
    for (column, clear) in columns.iter_mut().zip(&grid.clear[first..first + WIDTH]) {
        *column &= clear;
    }
    // Few grids have a face shape at all.
    if !grid.has_shapes() {
        return;
    }
    for (z, column) in columns.iter_mut().enumerate() {
        let row = first + z;
        let shapes = grid.shaped[row] | grid.shaped[row + WIDTH];
        let mut check = *column & shapes & !grid.only_air[layer * WIDTH + z];
        while check != 0 {
            let x = check.trailing_zeros() as usize;
            check &= check - 1;
            let state = |row: usize| -> &StateLight {
                if grid.shaped[row] & (1 << x) == 0 {
                    air
                } else {
                    grid.state_at(row * 64 + x)
                }
            };
            if state(row + WIDTH).occludes(state(row), DOWN) {
                *column &= !(1 << x);
            }
        }
    }
}
