//! The interpolation of one whole cell from its eight corners, with the arithmetic of
//! `upscale_fill` in the same order, so the bits are the same.

use super::upscale::Upscale;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::volume::Volume;

impl Upscale {
    /// Whether `cell` is exactly one cell of this linear interpolation.
    pub(super) fn fills_a_cell(&self, cell: &Volume) -> bool {
        let points = [cell.size_x, cell.size_y, cell.size_z];
        let mins = [cell.min_x, cell.min_y, cell.min_z];
        cell.step_x * cell.step_y * cell.step_z == 1
            && (0..3).all(|a| {
                let axis = self.axes[a];
                axis.linear
                    && java::index(axis.cell_size) == points[a]
                    && mins[a].rem_euclid(axis.cell_size) == 0
            })
    }

    /// Fills `out`, laid out by `cell`, from the samples of `grid`.
    pub(super) fn interpolate_cell(
        &self,
        grid: &Volume,
        samples: &[f32],
        cell: &Volume,
        out: &mut [f32],
    ) {
        let [ax, ay, az] = self.axes;
        let at = |lo: i32, min: i32, size: i32| java::index((lo - min) / size);
        let (gx, gy, gz) = (
            at(cell.min_x, grid.min_x, ax.cell_size),
            at(cell.min_y, grid.min_y, ay.cell_size),
            at(cell.min_z, grid.min_z, az.cell_size),
        );
        // The corners at x, x + 1 for y0z0, y1z0, y0z1, y1z1.
        let corners: [[f32; 2]; 4] = std::array::from_fn(|i| {
            std::array::from_fn(|x| samples[grid.index(gx + x, gy + i % 2, gz + i / 2)])
        });
        let step_y = 1.0 / java::i2f(ay.cell_size);
        let mut columns = out.chunks_exact_mut(cell.size_y);
        for x in 0..ax.cell_size {
            let a = java::i2f(x) / java::i2f(ax.cell_size);
            let along_x = corners.map(|[lo, hi]| (1.0 - a) * lo + a * hi);
            for z in 0..az.cell_size {
                let a = java::i2f(z) / java::i2f(az.cell_size);
                let low = (1.0 - a) * along_x[0] + a * along_x[2];
                let high = (1.0 - a) * along_x[1] + a * along_x[3];
                let step = (high - low) * step_y;
                if let Some(column) = columns.next() {
                    for (y, value) in column.iter_mut().enumerate() {
                        *value = low + step * java::i2f(java::count(y));
                    }
                }
            }
        }
    }
}
