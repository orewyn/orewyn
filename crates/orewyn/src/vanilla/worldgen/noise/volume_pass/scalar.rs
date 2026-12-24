//! One column at a time: the reference for the SIMD kernel, and the path for CPUs without
//! SIMD and for volumes with few columns.

use std::ops::Range;

use super::Pass;
use super::rows::Rows;
use crate::vanilla::worldgen::math::lerp3;

/// Adds the rows of the columns in `columns` to `buffer`.
pub(super) fn sample(pass: &Pass, rows: &Rows, columns: Range<usize>, buffer: &mut [f32]) {
    let size_y = pass.volume.size_y;
    for index in columns {
        let column = pass.column(index);
        let base = index * size_y + rows.start;
        let Some(out) = buffer.get_mut(base..base + rows.len) else {
            continue;
        };
        let (mut dxz, mut gy) = ([0.0; 8], [0.0; 8]);
        let mut last_floor_y = None;
        let points = rows.floor_y.iter().zip(&rows.y).zip(&rows.alpha);
        for (slot, ((&floor_y, &y), &alpha_y)) in out.iter_mut().zip(points) {
            if last_floor_y != Some(floor_y) {
                (dxz, gy) = pass.corners(&column, floor_y);
                last_floor_y = Some(floor_y);
            }
            let c = |i: usize, y: f32| dxz[i] + gy[i] * y;
            let value = lerp3(
                column.alpha_x,
                alpha_y,
                column.alpha_z,
                c(0, y),
                c(1, y),
                c(2, y - 1.0),
                c(3, y - 1.0),
                c(4, y),
                c(5, y),
                c(6, y - 1.0),
                c(7, y - 1.0),
            );
            *slot += pass.amplitude * value;
        }
    }
}
