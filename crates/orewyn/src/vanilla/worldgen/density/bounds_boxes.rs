//! The bounds that come from samples: the corners of an interpolation, and one layer of
//! what does not depend on Y.

use super::bounds::Bounds;
use super::graph::Graph;
use super::interval::Interval;
use super::node::Id;
use super::upscale::Upscale;
use super::volume_eval::{Values, VolumeEval};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::volume::Volume;

/// The indices of the points of an axis that surround `size` blocks from `lo`.
fn span(
    min: i32,
    step: i32,
    lo: i32,
    size: usize,
    count: usize,
) -> std::ops::RangeInclusive<usize> {
    let first = java::index((lo - min).div_euclid(step).max(0));
    let last = java::index((lo + java::count(size) - 1 - min).div_euclid(step).max(0)) + 1;
    first.min(count - 1)..=last.min(count - 1)
}

/// The range of the values at the grid points around `cell`.
pub(super) fn around(grid: &Volume, values: &Values, cell: &Volume) -> Interval {
    let xs = span(
        grid.min_x,
        grid.step_x,
        cell.min_x,
        cell.size_x,
        grid.size_x,
    );
    let ys = span(
        grid.min_y,
        grid.step_y,
        cell.min_y,
        cell.size_y,
        grid.size_y,
    );
    let zs = span(
        grid.min_z,
        grid.step_z,
        cell.min_z,
        cell.size_z,
        grid.size_z,
    );
    let mut out = Interval::EMPTY;
    for x in xs {
        for z in zs.clone() {
            for y in ys.clone() {
                out = out.union(Interval::point(values[grid.index(x, y, z)]));
            }
        }
    }
    out.widened()
}

impl Bounds {
    /// An interpolation stays between the samples around it.
    pub(super) fn upscale(
        &mut self,
        graph: &Graph,
        id: Id,
        u: &Upscale,
        cell: &Volume,
    ) -> Interval {
        let volume = self.volume;
        let (grid, values) = self.corners.entry(id).or_insert_with(|| {
            let grid = u.corner_grid(&volume);
            let values = VolumeEval::new(graph).get(u.input, &grid);
            (grid, values)
        });
        around(grid, values, cell)
    }

    /// The bounds of the input over the box of corners that `cell` interpolates between.
    pub(super) fn unsampled_upscale(
        &mut self,
        graph: &Graph,
        u: &Upscale,
        cell: &Volume,
    ) -> Interval {
        let grid = u.corner_grid(&self.volume);
        let cover = |min: i32, step: i32, lo: i32, size: usize, count: usize| {
            let points = span(min, step, lo, size, count);
            let first = min + java::count(*points.start()) * step;
            let blocks = (*points.end() - *points.start()) * java::index(step) + 1;
            (first, blocks)
        };
        let (x, size_x) = cover(
            grid.min_x,
            grid.step_x,
            cell.min_x,
            cell.size_x,
            grid.size_x,
        );
        let (y, size_y) = cover(
            grid.min_y,
            grid.step_y,
            cell.min_y,
            cell.size_y,
            grid.size_y,
        );
        let (z, size_z) = cover(
            grid.min_z,
            grid.step_z,
            cell.min_z,
            cell.size_z,
            grid.size_z,
        );
        let corners = Volume::new([size_x, size_y, size_z], [x, y, z]);
        self.of(graph, u.input, &corners, &grid).widened()
    }

    /// The exact range of a node that does not depend on Y, at the grid points around `cell`.
    pub(super) fn layer(
        &mut self,
        graph: &Graph,
        id: Id,
        cell: &Volume,
        grid: &Volume,
    ) -> Interval {
        let (values_grid, values) = self.layers.entry((id, grid.step_x)).or_insert_with(|| {
            let layer = Volume { size_y: 1, ..*grid };
            let values = VolumeEval::new(graph).get(id, &layer);
            (layer, values)
        });
        around(values_grid, values, cell)
    }
}
