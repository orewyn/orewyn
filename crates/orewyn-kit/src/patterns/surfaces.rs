//! Surfaces and solids: discs, domes, tori, cones, cylinders, boxes and clouds.

use alloc::vec::Vec;
use core::f64::consts::{GOLDEN_RATIO, TAU};

use super::{TooMany, frac, limit, ring};
use crate::geom::Vec3;
use crate::hash::unit;

fn golden(i: usize) -> f64 {
    TAU * (1.0 - 1.0 / GOLDEN_RATIO) * frac(i, 1)
}

fn each(points: usize, f: impl Fn(usize) -> Vec3) -> Result<Vec<Vec3>, TooMany> {
    limit(points)?;
    Ok((0..points).map(f).collect())
}

/// `points` points spread evenly over a horizontal disc, from the centre out.
///
/// # Errors
/// [`TooMany`] when `points` is over [`super::MAX_POINTS`].
pub fn disc(center: Vec3, radius: f64, points: usize) -> Result<Vec<Vec3>, TooMany> {
    each(points, |i| {
        let r = radius * libm::sqrt((frac(i, points) + frac(1, points) / 2.0).min(1.0));
        center + ring(r, golden(i), 0.0)
    })
}

/// `points` points spread evenly over the upper half of a sphere, from the
/// rim to the top.
///
/// # Errors
/// [`TooMany`] when `points` is over [`super::MAX_POINTS`].
pub fn dome(center: Vec3, radius: f64, points: usize) -> Result<Vec<Vec3>, TooMany> {
    each(points, |i| {
        let y = (frac(i, points) + frac(1, points) / 2.0).min(1.0);
        let r = libm::sqrt((1.0 - y * y).max(0.0));
        center + (ring(r, golden(i), 0.0) + Vec3::new(0.0, y, 0.0)) * radius
    })
}

/// A horizontal torus: `rings` small circles of radius `tube` around a
/// circle of radius `radius`, `per_ring` points on each.
///
/// # Errors
/// [`TooMany`] when `rings * per_ring` is over [`super::MAX_POINTS`].
pub fn torus(
    center: Vec3,
    radius: f64,
    tube: f64,
    rings: usize,
    per_ring: usize,
) -> Result<Vec<Vec3>, TooMany> {
    each(rings.saturating_mul(per_ring), |i| {
        let a = frac(i / per_ring.max(1), rings) * TAU;
        let b = frac(i % per_ring.max(1), per_ring) * TAU;
        center + ring(radius + tube * libm::cos(b), a, tube * libm::sin(b))
    })
}

/// The side of a cone standing on `base`, its tip `height` above.
///
/// # Errors
/// [`TooMany`] when `points` is over [`super::MAX_POINTS`].
pub fn cone(base: Vec3, radius: f64, height: f64, points: usize) -> Result<Vec<Vec3>, TooMany> {
    each(points, |i| {
        let t = 1.0 - libm::sqrt(1.0 - (frac(i, points) + frac(1, points) / 2.0).min(1.0));
        base + ring(radius * (1.0 - t), golden(i), height * t)
    })
}

/// The side of a cylinder standing on `base`.
///
/// # Errors
/// [`TooMany`] when `points` is over [`super::MAX_POINTS`].
pub fn cylinder(base: Vec3, radius: f64, height: f64, points: usize) -> Result<Vec<Vec3>, TooMany> {
    each(points, |i| {
        base + ring(radius, golden(i), height * frac(i, points))
    })
}

/// The twelve edges of the box from `a` to `b`, points at most `spacing` apart.
///
/// # Errors
/// [`TooMany`] as for [`super::line`].
pub fn box_edges(a: Vec3, b: Vec3, spacing: f64) -> Result<Vec<Vec3>, TooMany> {
    let pick = |bits: usize| {
        Vec3::new(
            if bits & 1 == 0 { a.x } else { b.x },
            if bits & 2 == 0 { a.y } else { b.y },
            if bits & 4 == 0 { a.z } else { b.z },
        )
    };
    let mut out = Vec::new();
    for from in 0..8 {
        for bit in [1, 2, 4] {
            if from & bit == 0 {
                out.extend(super::line(pick(from), pick(from | bit), spacing)?);
                limit(out.len())?;
            }
        }
    }
    Ok(out)
}

/// `points` random points inside a sphere. The same `seed` gives the same cloud.
///
/// # Errors
/// [`TooMany`] when `points` is over [`super::MAX_POINTS`].
pub fn ball(center: Vec3, radius: f64, points: usize, seed: u64) -> Result<Vec<Vec3>, TooMany> {
    each(points, |i| {
        let n = i as u64;
        let y = unit(seed, n, 0) * 2.0 - 1.0;
        let r = libm::sqrt((1.0 - y * y).max(0.0));
        let out = ring(r, unit(seed, n, 1) * TAU, y);
        center + out * (radius * libm::cbrt(unit(seed, n, 2)))
    })
}
