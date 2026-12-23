//! Points for particle effects: circles, curves, surfaces, solids and
//! pictures. The points are in blocks. Show them with `ctx.particle`, or
//! animate them with [`crate::fx`].
//!
//! ```
//! use orewyn_kit::geom::Vec3;
//! use orewyn_kit::patterns;
//!
//! let ring = patterns::circle(Vec3::new(0.5, 65.0, 0.5), 2.0, 32)?;
//! assert_eq!(ring.len(), 32);
//! # Ok::<(), patterns::TooMany>(())
//! ```

mod curves;
mod raster;
mod surfaces;

use alloc::vec::Vec;
use core::f64::consts::TAU;

use crate::geom::Vec3;

pub use curves::{
    arc, bezier, heart, lightning, lissajous, polyline, rose, sample, spiral, spline, star,
};
pub use raster::{art, text};
pub use surfaces::{ball, box_edges, cone, cylinder, disc, dome, torus};

/// The most points one pattern yields.
pub const MAX_POINTS: usize = 1 << 16;

/// A pattern that asks for more than [`MAX_POINTS`] points, or a line
/// whose spacing is not a positive number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooMany {
    /// The points asked for, or `usize::MAX` when there is no count.
    pub points: usize,
}

impl core::fmt::Display for TooMany {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "the pattern asks for {} points; the limit is {MAX_POINTS}",
            self.points
        )
    }
}

impl core::error::Error for TooMany {}

/// `points` points on a horizontal circle, from `+x` turning towards `+z`.
///
/// # Errors
/// [`TooMany`] when `points` is over [`MAX_POINTS`].
pub fn circle(center: Vec3, radius: f64, points: usize) -> Result<Vec<Vec3>, TooMany> {
    limit(points)?;
    Ok((0..points)
        .map(|i| center + ring(radius, frac(i, points) * TAU, 0.0))
        .collect())
}

/// `points` points on a helix that rises `height` blocks from `base` while
/// it makes `turns` turns.
///
/// # Errors
/// [`TooMany`] when `points` is over [`MAX_POINTS`].
pub fn helix(
    base: Vec3,
    radius: f64,
    height: f64,
    turns: f64,
    points: usize,
) -> Result<Vec<Vec3>, TooMany> {
    limit(points)?;
    let last = points.saturating_sub(1).max(1);
    Ok((0..points)
        .map(|i| {
            let t = frac(i, last);
            base + ring(radius, t * turns * TAU, t * height)
        })
        .collect())
}

/// Points from `from` to `to`, both included, at most `spacing` blocks apart.
///
/// # Errors
/// [`TooMany`] when the line needs more than [`MAX_POINTS`] points, or
/// `spacing` is not a positive number.
pub fn line(from: Vec3, to: Vec3, spacing: f64) -> Result<Vec<Vec3>, TooMany> {
    let length = from.distance(to);
    if spacing.is_nan() || spacing <= 0.0 || !length.is_finite() {
        return Err(TooMany { points: usize::MAX });
    }
    let steps = libm::ceil(length / spacing);
    if steps >= frac(MAX_POINTS, 1) {
        return Err(TooMany { points: usize::MAX });
    }
    // steps is below MAX_POINTS and not negative, so the cast is exact.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked above"
    )]
    let steps = (steps as usize).max(1);
    Ok((0..=steps)
        .map(|i| from + (to - from) * frac(i, steps))
        .collect())
}

/// `points` points spread evenly over a sphere: the Fibonacci lattice,
/// from the bottom to the top.
///
/// # Errors
/// [`TooMany`] when `points` is over [`MAX_POINTS`].
pub fn sphere(center: Vec3, radius: f64, points: usize) -> Result<Vec<Vec3>, TooMany> {
    limit(points)?;
    let golden = TAU * (1.0 - 1.0 / core::f64::consts::GOLDEN_RATIO);
    Ok((0..points)
        .map(|i| {
            let y = -1.0 + (2.0 * frac(i, points) + frac(1, points));
            let r = libm::sqrt((1.0 - y * y).max(0.0));
            let a = golden * frac(i, 1);
            center + Vec3::new(r * libm::cos(a), y, r * libm::sin(a)) * radius
        })
        .collect())
}

/// The outline of a regular polygon with `sides` corners on a horizontal
/// circle, `per_side` points on each side (the first corner included).
///
/// # Errors
/// [`TooMany`] when `sides * per_side` is over [`MAX_POINTS`].
pub fn polygon(
    center: Vec3,
    radius: f64,
    sides: usize,
    per_side: usize,
) -> Result<Vec<Vec3>, TooMany> {
    limit(sides.saturating_mul(per_side))?;
    let corner = |k: usize| center + ring(radius, frac(k, sides) * TAU, 0.0);
    let mut out = Vec::with_capacity(sides * per_side);
    for k in 0..sides {
        let (a, b) = (corner(k), corner(k + 1));
        out.extend((0..per_side).map(|i| a + (b - a) * frac(i, per_side)));
    }
    Ok(out)
}

/// Turns every point by `yaw` degrees about the vertical line through
/// `pivot` ([`Vec3::rotate_yaw`]).
pub fn rotate(points: &mut [Vec3], pivot: Vec3, yaw: f64) {
    for p in points {
        *p = pivot + (*p - pivot).rotate_yaw(yaw);
    }
}

fn limit(points: usize) -> Result<(), TooMany> {
    if points > MAX_POINTS {
        Err(TooMany { points })
    } else {
        Ok(())
    }
}

/// `i / n` as a float; both are at most `MAX_POINTS`, so the casts are exact.
#[allow(clippy::cast_precision_loss, reason = "both are small, see above")]
fn frac(i: usize, n: usize) -> f64 {
    i as f64 / n.max(1) as f64
}

fn ring(radius: f64, angle: f64, y: f64) -> Vec3 {
    Vec3::new(radius * libm::cos(angle), y, radius * libm::sin(angle))
}

#[cfg(test)]
mod tests;
