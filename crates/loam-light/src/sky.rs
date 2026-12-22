//! Sky light sources: the cells of each column that see the sky.
//!
//! Vanilla keeps for each column of a chunk the lowest y where light is 15 straight from the sky
//! (`ChunkSkyLightSources`). A column is open from the top down to the first block that has
//! dampening or whose shape closes the gap to the block above it. One mask holds a whole row of
//! columns, so a row costs one `and` unless it has face shapes.

use crate::grid::{Grid, WIDTH};
use crate::props::StateLight;

/// Direction indexes in the report.
const DOWN: usize = 0;

/// The cells that have full sky light, one mask for each row of the grid.
///
/// Like vanilla, a chunk section that holds only air resets the block above to air: a shape
/// that closes the gap at the bottom of the section above it is forgotten.
pub fn open_cells(grid: &Grid<'_>) -> Vec<u64> {
    let mut open = vec![0u64; grid.rows()];
    let mut columns = grid.present;
    let air = grid.props.get(grid.props.air());
    for y in (1..=grid.layers * 16).rev() {
        let layer = (y - 1) / 16;
        let in_world = layer >= 1 && layer <= grid.sections;
        for (z, column) in columns.iter_mut().enumerate() {
            let row = y * WIDTH + z;
            if in_world {
                *column &= grid.clear[row];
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
            open[row] = *column;
        }
        // Nothing opens again below a row where every column has closed.
        if columns.iter().all(|c| *c == 0) {
            break;
        }
    }
    open
}
