//! Sky light sources: the lowest cell of each column that sees the sky, and the first light.
//!
//! Vanilla keeps for each column of a chunk the lowest y where light is 15 straight from the sky
//! (`ChunkSkyLightSources`). A column is open from the top down to the first block that has
//! dampening or whose shape closes the gap to the block above it.

use crate::light::grid::{Grid, WIDTH};
use crate::light::props::{LightProps, StateLight};
use crate::light::spread::Queue;

/// Direction indexes in the report.
const DOWN: usize = 0;

/// A column that is open to the bottom of the grid.
const OPEN: usize = 0;

/// Whether light cannot go straight down from `above` into `below` (vanilla `isEdgeOccluded`).
fn edge_occluded(above: &StateLight, below: &StateLight) -> bool {
    below.dampening != 0 || above.occludes(below, DOWN)
}

/// The lowest grid row of the column `(x, z)` that has full sky light, or [`OPEN`] when the column
/// is open down to the lowest row.
///
/// Like vanilla, a chunk section that holds only air resets the block above to air: a shape
/// that closes the gap at the bottom of the section above it is forgotten.
fn lowest_source(props: &LightProps, grid: &Grid, x: usize, z: usize) -> usize {
    let chunk = (x - 1) / 16 + (z - 1) / 16 * 3;
    let air = props.get(props.air());
    let mut above = air;
    for s in (0..grid.sections).rev() {
        if grid.only_air[chunk * grid.sections + s] {
            above = air;
            continue;
        }
        let top = (s + 2) * 16;
        for y in (top - 15..=top).rev() {
            let below = props.get(grid.classes[Grid::index(x, y, z)]);
            if edge_occluded(above, below) {
                return y + 1;
            }
            above = below;
        }
    }
    OPEN
}

/// Sets the sources in `light` and queues the cells that pass light sideways or down.
pub fn seed(props: &LightProps, grid: &Grid, light: &mut [u8], queue: &mut Queue) {
    let mut lowest = vec![usize::MAX; WIDTH * WIDTH];
    for z in 1..WIDTH - 1 {
        for x in 1..WIDTH - 1 {
            if grid.classes[Grid::index(x, 1, z)] != props.wall() {
                lowest[z * WIDTH + x] = lowest_source(props, grid, x, z);
            }
        }
    }
    let top = (grid.sections + 2) * 16;
    for z in 1..WIDTH - 1 {
        for x in 1..WIDTH - 1 {
            let own = lowest[z * WIDTH + x];
            if own == usize::MAX {
                continue;
            }
            let side = |dx: isize, dz: isize| {
                let (nx, nz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
                lowest[nz * WIDTH + nx]
            };
            let highest = [side(-1, 0), side(1, 0), side(0, -1), side(0, 1)]
                .into_iter()
                .filter(|v| *v != usize::MAX)
                .max()
                .unwrap_or(0);
            let first = if own == OPEN { 1 } else { own };
            for y in first..=top {
                let cell = Grid::index(x, y, z);
                light[cell] = 15;
                if y == own || y < highest {
                    queue.push(15, cell);
                }
            }
        }
    }
}
