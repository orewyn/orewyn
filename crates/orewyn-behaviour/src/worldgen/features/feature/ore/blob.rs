//! The blob of `ore`: spheres along a line, and the columns they touch.

use super::Ore;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::math::{floor, sin};
use crate::vanilla::worldgen::random::{RandomSource, WorldgenRandom};

impl Ore {
    /// The spheres along the line: x, y, z and radius of each.
    pub(super) fn blob_spheres(
        &self,
        random: &mut WorldgenRandom,
        line: [f64; 6],
    ) -> (Vec<f64>, f64) {
        let [x0, x1, z0, z1, y0, y1] = line;
        let n = java::index(self.size);
        let mut data = vec![0.0f64; n * 4];
        let mut max_radius = 0.0f64;
        for i in 0..n {
            let step = java::i2f(java::count(i)) / java::i2f(self.size);
            let t = f64::from(step);
            let (xx, yy, zz) = (x0 + t * (x1 - x0), y0 + t * (y1 - y0), z0 + t * (z1 - z0));
            let ss = random.next_double() * f64::from(self.size) / 16.0;
            let r = f64::midpoint(
                f64::from(sin(f64::from(std::f32::consts::PI * step)) + 1.0) * ss,
                1.0,
            );
            data[i * 4..i * 4 + 4].copy_from_slice(&[xx, yy, zz, r]);
            max_radius = max_radius.max(r);
        }
        (data, max_radius)
    }

    /// Drops the spheres that lie inside a bigger neighbour.
    pub(super) fn prune(&self, mut data: Vec<f64>, line: [f64; 6], max_radius: f64) -> Vec<f64> {
        let [x0, x1, z0, z1, y0, y1] = line;
        let n = java::index(self.size);
        let (dx, dy, dz) = (x1 - x0, y1 - y0, z1 - z0);
        let step_dist = (dx * dx + dy * dy + dz * dz).sqrt() / f64::from(self.size);
        for i in 0..n.saturating_sub(1) {
            if data[i * 4 + 3] <= 0.0 {
                continue;
            }
            let radius = data[i * 4 + 3];
            for j in i + 1..n {
                let other = data[j * 4 + 3];
                if other <= 0.0 {
                    continue;
                }
                let dist = f64::from(java::count(j - i)) * step_dist;
                let dr = radius - other;
                if dr * dr > dist * dist {
                    if dr <= 0.0 {
                        data[i * 4 + 3] = -1.0;
                        break;
                    }
                    data[j * 4 + 3] = -1.0;
                }
                if dist > max_radius {
                    break;
                }
            }
        }
        data
    }

    /// The lowest and highest Y of every column that a sphere touches, and the touched range.
    pub(super) fn columns(
        &self,
        data: &[f64],
        grid: (i32, i32, i32),
        (min_y, max_y): (i32, i32),
    ) -> Columns {
        let (x_start, z_start, size_xz) = grid;
        let size = java::index(size_xz);
        let mut cols = Columns {
            min: vec![i32::MAX; size * size],
            max: vec![i32::MIN; size * size],
            touched: (size_xz, -1, size_xz, -1),
        };
        let (grid_max_x, grid_max_z) = (x_start + size_xz - 1, z_start + size_xz - 1);
        for i in 0..java::index(self.size) {
            let r = data[i * 4 + 3];
            if r < 0.0 {
                continue;
            }
            let r_sq = r * r;
            let (xx, yy, zz) = (data[i * 4], data[i * 4 + 1], data[i * 4 + 2]);
            let x_min = floor(xx - r).max(x_start);
            let z_min = floor(zz - r).max(z_start);
            let x_max =
                java::l2i(i64::from(floor(xx + r)).clamp(i64::from(x_min), i64::from(grid_max_x)));
            let z_max =
                java::l2i(i64::from(floor(zz + r)).clamp(i64::from(z_min), i64::from(grid_max_z)));
            let t = &mut cols.touched;
            *t = (
                t.0.min(x_min - x_start),
                t.1.max(x_max - x_start),
                t.2.min(z_min - z_start),
                t.3.max(z_max - z_start),
            );
            for x in x_min..=x_max {
                let dx = f64::from(x) + 0.5 - xx;
                let after_x = r_sq - dx * dx;
                if after_x <= 0.0 {
                    continue;
                }
                let row = i64::from((x - x_start) * size_xz - z_start);
                for z in z_min..=z_max {
                    let dz = f64::from(z) + 0.5 - zz;
                    let remaining = after_x - dz * dz;
                    if remaining <= 0.0 {
                        continue;
                    }
                    let half = remaining.sqrt();
                    let y_low = (floor(yy - 0.5 - half) + 1).max(min_y);
                    let y_high = (java::d2i((yy - 0.5 + half).ceil()) - 1).min(max_y);
                    if y_low <= y_high {
                        let index = java::index(java::l2i(row + i64::from(z)));
                        cols.min[index] = cols.min[index].min(y_low);
                        cols.max[index] = cols.max[index].max(y_high);
                    }
                }
            }
        }
        cols
    }

    pub(super) fn write_columns(
        &self,
        ctx: &mut Ctx,
        cols: &Columns,
        grid: (i32, i32, i32),
    ) -> bool {
        let (x_start, z_start, size_xz) = grid;
        let (tx0, tx1, tz0, tz1) = cols.touched;
        let mut placed = 0;
        for gx in tx0..=tx1 {
            let xx = x_start + gx;
            for gz in tz0..=tz1 {
                let index = java::index(gx * size_xz + gz);
                let y_min = cols.min[index];
                if y_min == i32::MAX {
                    continue;
                }
                let zz = z_start + gz;
                for y in y_min..=cols.max[index] {
                    placed += i32::from(self.place_ore(ctx, [xx, y, zz]));
                }
            }
        }
        placed > 0
    }

    /// Puts the ore at a position if a target takes the block there; whether it did.
    fn place_ore(&self, ctx: &mut Ctx, [x, y, z]: [i32; 3]) -> bool {
        if !ctx.region.can_write(x, z) {
            return false;
        }
        let state = ctx.region.get(x, y, z);
        for (test, replace) in &self.targets {
            if test.test(ctx.region, state, y, ctx.random) {
                let takes = self.check_air_exposure(ctx.region, ctx.random, [x, y, z]);
                if takes {
                    ctx.region.set_raw(x, y, z, *replace);
                }
                return takes;
            }
        }
        false
    }
}

/// The Y range of each grid column, and the touched part of the grid.
pub(super) struct Columns {
    pub(super) min: Vec<i32>,
    pub(super) max: Vec<i32>,
    /// Lowest and highest touched grid X, then Z.
    pub(super) touched: (i32, i32, i32, i32),
}
