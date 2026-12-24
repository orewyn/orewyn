//! The sample grid of an `upscale` over a volume, which its bounds read.

use super::upscale::{Axis, Upscale};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::volume::Volume;

impl Upscale {
    /// The sample points that cover `volume`, which has one block between points.
    pub(super) fn corner_grid(&self, volume: &Volume) -> Volume {
        let axis = |a: Axis, min: i32, size: usize| {
            let cell = a.cell_size;
            let first = min.div_euclid(cell);
            let last = (min + java::count(size) - 1).div_euclid(cell) + 1;
            (first * cell, java::index(last - first + 1), cell)
        };
        let [ax, ay, az] = self.axes;
        let (min_x, size_x, step_x) = axis(ax, volume.min_x, volume.size_x);
        let (min_y, size_y, step_y) = axis(ay, volume.min_y, volume.size_y);
        let (min_z, size_z, step_z) = axis(az, volume.min_z, volume.size_z);
        Volume {
            size_x,
            size_y,
            size_z,
            min_x,
            min_y,
            min_z,
            step_x,
            step_y,
            step_z,
        }
    }
}
