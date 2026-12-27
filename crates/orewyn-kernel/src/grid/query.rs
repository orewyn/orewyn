//! The queries of the grid: box, radius and nearest.

use super::{Cell, SpatialGrid, cell};
use crate::kernel::store::EntityId;

/// The first radius that [`SpatialGrid::nearest`] searches.
const FIRST_REACH: f64 = 16.0;
/// The widest search of [`SpatialGrid::nearest`]: more than a world is wide.
const WORLD_REACH: f64 = 1.0e8;

/// The squared distance between two points.
fn distance_squared(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum()
}

/// The box that reaches `by` blocks from a point along each axis.
fn around(center: [f64; 3], by: f64) -> ([f64; 3], [f64; 3]) {
    (center.map(|v| v - by), center.map(|v| v + by))
}

impl SpatialGrid {
    /// Calls `visit` for each entity inside the box, bounds included, in no
    /// order that a caller may rely on. It allocates nothing. The y bounds
    /// may be infinite, for a whole column.
    pub fn visit_box(
        &self,
        min: [f64; 3],
        max: [f64; 3],
        mut visit: impl FnMut(EntityId, [f64; 3]),
    ) {
        if !(0..3).all(|i| min[i] <= max[i]) {
            return;
        }
        let (low, high) = (cell(min), cell(max));
        let mut scan = |entries: &[(EntityId, [f64; 3])]| {
            for &(id, p) in entries {
                if (0..3).all(|i| p[i] >= min[i] && p[i] <= max[i]) {
                    visit(id, p);
                }
            }
        };
        // A box wider than the grid is cheaper to answer from the cells.
        let columns = u64::from(high[0].abs_diff(low[0]));
        if columns >= u64::try_from(self.cells.len()).unwrap_or(u64::MAX) {
            self.cells.values().for_each(|c| scan(c));
            return;
        }
        for x in low[0]..=high[0] {
            let from: Cell = [x, low[1], low[2]];
            let to: Cell = [x, high[1], high[2]];
            self.cells.range(from..=to).for_each(|(_, c)| scan(c));
        }
    }

    /// Fills `out` with the entities inside the box, bounds included, in ID
    /// order.
    pub fn within_box(&self, min: [f64; 3], max: [f64; 3], out: &mut Vec<EntityId>) {
        out.clear();
        self.visit_box(min, max, |id, _| out.push(id));
        out.sort_unstable();
    }

    /// Fills `out` with the entities at most `radius` blocks from `center`,
    /// in ID order. A negative radius matches nothing.
    pub fn within_radius(&self, center: [f64; 3], radius: f64, out: &mut Vec<EntityId>) {
        out.clear();
        if radius < 0.0 || radius.is_nan() {
            return;
        }
        let (min, max) = around(center, radius);
        let limit = radius * radius;
        self.visit_box(min, max, |id, p| {
            if distance_squared(p, center) <= limit {
                out.push(id);
            }
        });
        out.sort_unstable();
    }

    /// The closest entity that `accept` takes, at most `max_radius` blocks
    /// from `center`. Of two at the same distance, the lower ID wins.
    #[must_use]
    pub fn nearest(
        &self,
        center: [f64; 3],
        max_radius: f64,
        mut accept: impl FnMut(EntityId) -> bool,
    ) -> Option<EntityId> {
        if max_radius < 0.0 || max_radius.is_nan() {
            return None;
        }
        let max_radius = max_radius.min(WORLD_REACH);
        let mut reach = FIRST_REACH;
        loop {
            let radius = reach.min(max_radius);
            let (min, max) = around(center, radius);
            let mut best: Option<(f64, EntityId)> = None;
            self.visit_box(min, max, |id, p| {
                let d = distance_squared(p, center);
                let closer = best.is_none_or(|(b, at)| d < b || (d <= b && id < at));
                if d <= radius * radius && closer && accept(id) {
                    best = Some((d, id));
                }
            });
            if best.is_some() || radius >= max_radius {
                return best.map(|b| b.1);
            }
            reach *= 2.0;
        }
    }
}
