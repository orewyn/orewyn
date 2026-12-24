//! The four aquifer centres nearest to a block.
//!
//! All blocks of a box of 16 by 12 by 16 have the same twelve candidates, and the fill walks
//! such a box block after block, so the candidates are kept for the next block.

use super::noise_based::{NoiseBasedAquifer, grid_x, grid_y};
use crate::vanilla::worldgen::math::java;

/// The twelve candidate centres of one anchor cell, in vanilla's order.
#[derive(Default)]
pub(super) struct Candidates {
    anchor: Option<[i32; 3]>,
    x: [i32; 12],
    y: [i32; 12],
    z: [i32; 12],
    index: [usize; 12],
}

impl NoiseBasedAquifer {
    /// The squared distances to the four nearest centres, nearest first, and their places in
    /// the grid.
    pub(super) fn nearest(&mut self, bx: i32, by: i32, bz: i32) -> ([i32; 4], [usize; 4]) {
        let anchor = [grid_x(bx - 5), grid_y(by + 1), grid_x(bz - 5)];
        if self.candidates.anchor != Some(anchor) {
            self.gather(anchor);
        }
        let c = &self.candidates;
        // A distance and, below it, the order in which vanilla's loop saw the centre,
        // reversed: of equal distances the later one is nearer. The distances of
        // neighbouring cells are far below the 28 bits that are left.
        let mut keys = [0_u32; 12];
        for (i, key) in keys.iter_mut().enumerate() {
            let (dx, dy, dz) = (c.x[i] - bx, c.y[i] - by, c.z[i] - bz);
            let distance = dx * dx + dy * dy + dz * dz;
            *key = (distance.cast_unsigned() << 4) | (15 - java::count(i).cast_unsigned());
        }
        let mut best = [u32::MAX; 4];
        for mut key in keys {
            for slot in &mut best {
                let nearer = key.min(*slot);
                key = key.max(*slot);
                *slot = nearer;
            }
        }
        (
            best.map(|key| (key >> 4).cast_signed()),
            best.map(|key| c.index[15 - (key & 15) as usize]),
        )
    }

    fn gather(&mut self, anchor: [i32; 3]) {
        let mut i = 0;
        for x1 in 0..=1 {
            for y1 in -1..=1 {
                for z1 in 0..=1 {
                    let (gx, gy, gz) = (anchor[0] + x1, anchor[1] + y1, anchor[2] + z1);
                    let index = self.index(gx, gy, gz);
                    let [x, y, z] = self.location(index, gx, gy, gz);
                    let c = &mut self.candidates;
                    (c.x[i], c.y[i], c.z[i], c.index[i]) = (x, y, z, index);
                    i += 1;
                }
            }
        }
        self.candidates.anchor = Some(anchor);
    }
}
