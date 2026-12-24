//! `WorldCarver.carveEllipsoid` and `canReach`.

use super::mask::CarverOutput;
use crate::vanilla::worldgen::math::floor;

/// A chunk position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkPos {
    /// The chunk X.
    pub x: i32,
    /// The chunk Z.
    pub z: i32,
}

impl ChunkPos {
    /// `getMinBlockX`.
    #[must_use]
    pub fn min_block_x(self) -> i32 {
        self.x << 4
    }

    /// `getMinBlockZ`.
    #[must_use]
    pub fn min_block_z(self) -> i32 {
        self.z << 4
    }

    /// `getBlockX(offset)`.
    #[must_use]
    pub fn block_x(self, offset: i32) -> i32 {
        (self.x << 4) + offset
    }

    /// `getBlockZ(offset)`.
    #[must_use]
    pub fn block_z(self, offset: i32) -> i32 {
        (self.z << 4) + offset
    }
}

/// `CarveSkipChecker`: whether a point of the ellipsoid stays solid.
pub type SkipChecker<'a> = &'a dyn Fn(f64, f64, f64, i32) -> bool;

/// `carveEllipsoid`: carves every block inside the ellipsoid that the checker keeps.
#[allow(clippy::too_many_arguments, reason = "vanilla's signature")]
pub fn carve_ellipsoid(
    chunk: ChunkPos,
    x: f64,
    y: f64,
    z: f64,
    horizontal_radius: f64,
    vertical_radius: f64,
    output: &mut dyn CarverOutput,
    skip: SkipChecker<'_>,
) {
    let center_x = f64::from(chunk.block_x(8));
    let center_z = f64::from(chunk.block_z(8));
    let max_delta = 16.0 + horizontal_radius * 2.0;
    if (x - center_x).abs() > max_delta || (z - center_z).abs() > max_delta {
        return;
    }
    let chunk_min_x = chunk.min_block_x();
    let chunk_min_z = chunk.min_block_z();
    let min_x = (floor(x - horizontal_radius) - chunk_min_x - 1).max(0);
    let max_x = (floor(x + horizontal_radius) - chunk_min_x).min(15);
    let min_y = (floor(y - vertical_radius) - 1).max(output.min_y());
    let max_y = (floor(y + vertical_radius) + 1).min(output.max_y());
    let min_z = (floor(z - horizontal_radius) - chunk_min_z - 1).max(0);
    let max_z = (floor(z + horizontal_radius) - chunk_min_z).min(15);
    for xi in min_x..=max_x {
        let xd = (f64::from(chunk.block_x(xi)) + 0.5 - x) / horizontal_radius;
        for zi in min_z..=max_z {
            let zd = (f64::from(chunk.block_z(zi)) + 0.5 - z) / horizontal_radius;
            if xd * xd + zd * zd >= 1.0 {
                continue;
            }
            for world_y in (min_y + 1..=max_y).rev() {
                let yd = (f64::from(world_y) - 0.5 - y) / vertical_radius;
                if !skip(xd, yd, zd, world_y) {
                    output.carve(xi, world_y, zi);
                }
            }
        }
    }
}

/// `canReach`: whether a tunnel at this step can still touch the chunk.
#[must_use]
pub fn can_reach(chunk: ChunkPos, x: f64, z: f64, step: i32, total: i32, thickness: f32) -> bool {
    let xd = x - f64::from(chunk.block_x(8));
    let zd = z - f64::from(chunk.block_z(8));
    let remaining = f64::from(total - step);
    let rr = f64::from(thickness + 2.0 + 16.0);
    xd * xd + zd * zd - remaining * remaining <= rr * rr
}
