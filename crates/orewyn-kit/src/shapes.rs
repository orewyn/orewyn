//! Block positions of shapes: cuboids, spheres, cylinders, circles and lines.
//!
//! Every shape except [`line`] comes in a fixed order: by `y`, then `z`,
//! then `x`, each ascending. A shape scans its bounding box, so a shape whose
//! box holds more than [`MAX_VOLUME`] blocks, or which yields more than
//! [`MAX_BLOCKS`], fails with [`TooLarge`] before it uses the plugin's time.
//!
//! ```
//! use orewyn_kit::geom::BlockPos;
//! use orewyn_kit::shapes::{self, Fill};
//!
//! let room = shapes::cuboid(BlockPos::new(0, 0, 0), BlockPos::new(4, 3, 4), Fill::Hollow)?;
//! assert_eq!(room.len(), 5 * 4 * 5 - 3 * 2 * 3);
//! # Ok::<(), shapes::TooLarge>(())
//! ```

use alloc::vec::Vec;

use crate::geom::BlockPos;

mod path;
pub use path::line;

/// The most positions one shape yields.
pub const MAX_BLOCKS: usize = 1 << 20;

/// The most blocks one shape's bounding box may hold.
pub const MAX_VOLUME: u64 = 1 << 22;

/// Whether a shape is solid or only its surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    /// Every block inside.
    Solid,
    /// Only the blocks that touch the outside on a face.
    Hollow,
}

/// A shape that is too large: its bounding box or its result is over the limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLarge {
    /// The blocks the bounding box holds.
    pub volume: u64,
}

impl core::fmt::Display for TooLarge {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "the shape's box holds {} blocks; the limit is {MAX_VOLUME} blocks and {MAX_BLOCKS} results",
            self.volume
        )
    }
}

impl core::error::Error for TooLarge {}

/// Every block in the box from `a` to `b`, both included.
///
/// # Errors
/// [`TooLarge`] when the box holds more than [`MAX_VOLUME`] blocks.
pub fn cuboid(a: BlockPos, b: BlockPos, fill: Fill) -> Result<Vec<BlockPos>, TooLarge> {
    let (lo, hi) = bounds(a, b);
    scan(lo, hi, |p| {
        fill == Fill::Solid
            || p.x == lo.x
            || p.x == hi.x
            || p.y == lo.y
            || p.y == hi.y
            || p.z == lo.z
            || p.z == hi.z
    })
}

/// The four vertical sides of the box from `a` to `b`, without floor and ceiling.
///
/// # Errors
/// [`TooLarge`] when the box holds more than [`MAX_VOLUME`] blocks.
pub fn walls(a: BlockPos, b: BlockPos) -> Result<Vec<BlockPos>, TooLarge> {
    let (lo, hi) = bounds(a, b);
    scan(lo, hi, |p| {
        p.x == lo.x || p.x == hi.x || p.z == lo.z || p.z == hi.z
    })
}

/// The twelve edges of the box from `a` to `b`: a wire frame.
///
/// # Errors
/// [`TooLarge`] when the box holds more than [`MAX_VOLUME`] blocks.
pub fn edges(a: BlockPos, b: BlockPos) -> Result<Vec<BlockPos>, TooLarge> {
    let (lo, hi) = bounds(a, b);
    scan(lo, hi, |p| {
        let on = [
            p.x == lo.x || p.x == hi.x,
            p.y == lo.y || p.y == hi.y,
            p.z == lo.z || p.z == hi.z,
        ];
        on.iter().filter(|b| **b).count() >= 2
    })
}

/// The blocks whose offset from `center` is at most `radius` long.
/// A radius of 1 gives 7 blocks; use a radius such as 2.5 for a rounder ball.
///
/// # Errors
/// [`TooLarge`] when the bounding box holds more than [`MAX_VOLUME`] blocks.
pub fn sphere(center: BlockPos, radius: f64, fill: Fill) -> Result<Vec<BlockPos>, TooLarge> {
    let r2 = radius * radius;
    let inside = |dx: i32, dy: i32, dz: i32| {
        let (x, y, z) = (f64::from(dx), f64::from(dy), f64::from(dz));
        x * x + y * y + z * z <= r2
    };
    let n = reach(radius);
    let (lo, hi) = (center.offset(-n, -n, -n), center.offset(n, n, n));
    scan(lo, hi, |p| {
        let (dx, dy, dz) = (p.x - center.x, p.y - center.y, p.z - center.z);
        inside(dx, dy, dz)
            && (fill == Fill::Solid
                || NEIGHBOURS
                    .iter()
                    .any(|(x, y, z)| !inside(dx + x, dy + y, dz + z)))
    })
}

/// A vertical cylinder standing on `base`, `height` blocks tall. A hollow
/// cylinder is its side wall only, open at both ends.
///
/// # Errors
/// [`TooLarge`] when the bounding box holds more than [`MAX_VOLUME`] blocks.
pub fn cylinder(
    base: BlockPos,
    radius: f64,
    height: u32,
    fill: Fill,
) -> Result<Vec<BlockPos>, TooLarge> {
    let r2 = radius * radius;
    let inside = |dx: i32, dz: i32| {
        let (x, z) = (f64::from(dx), f64::from(dz));
        x * x + z * z <= r2
    };
    let n = reach(radius);
    let top = i32::try_from(height).unwrap_or(i32::MAX).saturating_sub(1);
    if height == 0 {
        return Ok(Vec::new());
    }
    let (lo, hi) = (base.offset(-n, 0, -n), base.offset(n, top, n));
    scan(lo, hi, |p| {
        let (dx, dz) = (p.x - base.x, p.z - base.z);
        inside(dx, dz)
            && (fill == Fill::Solid
                || [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|(x, z)| !inside(dx + x, dz + z)))
    })
}

/// A horizontal ring one block thick around `center`.
///
/// # Errors
/// [`TooLarge`] when the bounding box holds more than [`MAX_VOLUME`] blocks.
pub fn circle(center: BlockPos, radius: f64) -> Result<Vec<BlockPos>, TooLarge> {
    cylinder(center, radius, 1, Fill::Hollow)
}

const NEIGHBOURS: [(i32, i32, i32); 6] = [
    (1, 0, 0),
    (-1, 0, 0),
    (0, 1, 0),
    (0, -1, 0),
    (0, 0, 1),
    (0, 0, -1),
];

// The float to integer cast saturates, and MAX_VOLUME stops a huge radius before it matters.
#[allow(
    clippy::cast_possible_truncation,
    reason = "the cast saturates, see above"
)]
fn reach(radius: f64) -> i32 {
    if radius.is_nan() || radius < 0.0 {
        return -1;
    }
    libm::floor(radius.min(f64::from(i32::MAX / 4))) as i32
}

fn bounds(a: BlockPos, b: BlockPos) -> (BlockPos, BlockPos) {
    (
        BlockPos::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)),
        BlockPos::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)),
    )
}

fn scan(
    lo: BlockPos,
    hi: BlockPos,
    keep: impl Fn(BlockPos) -> bool,
) -> Result<Vec<BlockPos>, TooLarge> {
    if lo.x > hi.x || lo.y > hi.y || lo.z > hi.z {
        return Ok(Vec::new());
    }
    let side = |l: i32, h: i32| (i64::from(h) - i64::from(l)).unsigned_abs() + 1;
    let volume = side(lo.x, hi.x)
        .saturating_mul(side(lo.y, hi.y))
        .saturating_mul(side(lo.z, hi.z));
    if volume > MAX_VOLUME {
        return Err(TooLarge { volume });
    }
    let mut out = Vec::new();
    for y in lo.y..=hi.y {
        for z in lo.z..=hi.z {
            out.extend(
                (lo.x..=hi.x)
                    .map(|x| BlockPos::new(x, y, z))
                    .filter(|p| keep(*p)),
            );
        }
    }
    if out.len() > MAX_BLOCKS {
        return Err(TooLarge { volume });
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
