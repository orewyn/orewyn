//! The Y part of a volume pass, the same for every column.

use super::{Pass, compute_fudge_y};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::math::{floor, smoothstep};
use crate::vanilla::worldgen::noise::gradient::GradientNoise;

/// The rows that are prepared at once, so that they fit on the stack. The terrain's
/// volumes have at most 49.
pub(super) const ROWS: usize = 64;

/// Up to [`ROWS`] rows of a volume, from row `start`.
pub(super) struct Rows {
    pub(super) start: usize,
    pub(super) len: usize,
    /// The lattice Y of each row.
    pub(super) floor_y: [i32; ROWS],
    /// The Y within the cell, after smearing.
    pub(super) y: [f32; ROWS],
    /// The blend weight of Y.
    pub(super) alpha: [f32; ROWS],
}

impl Rows {
    pub(super) fn new(pass: &Pass, start: usize) -> Self {
        let mut rows = Self {
            start,
            len: (pass.volume.size_y - start).min(ROWS),
            floor_y: [0; ROWS],
            y: [0.0; ROWS],
            alpha: [0.0; ROWS],
        };
        let slots = rows
            .floor_y
            .iter_mut()
            .zip(&mut rows.y)
            .zip(&mut rows.alpha);
        for (i, ((floor_y, out_y), alpha)) in slots.take(rows.len).enumerate() {
            let original_y = f64::from(pass.volume.block_y(start + i)) * pass.y_scale;
            let y = GradientNoise::wrap(original_y) + pass.noise.offset[1];
            *floor_y = floor(y);
            let ry = y - f64::from(*floor_y);
            let fudge = pass
                .fudge_y_scale
                .map_or(0.0, |s| compute_fudge_y(original_y, ry, s));
            *out_y = java::d2f(ry - fudge);
            *alpha = smoothstep(java::d2f(ry));
        }
        rows
    }
}
