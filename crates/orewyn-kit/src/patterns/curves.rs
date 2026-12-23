//! Curves: arcs, splines, stars, spirals and the classic parametric figures.
//! Flat figures lie in the horizontal plane around their centre; turn them
//! with [`Vec3::rotate_about`] or a [`crate::fx::Layer`].

use alloc::vec::Vec;
use core::f64::consts::TAU;

use super::{MAX_POINTS, TooMany, frac, limit, ring};
use crate::geom::Vec3;
use crate::hash::unit;

/// `points` points of a curve: `f` is asked for the point at `t`, from 0 to
/// 1, both ends included. Any shape that has a formula is one call away.
///
/// # Errors
/// [`TooMany`] when `points` is over [`MAX_POINTS`].
pub fn sample(points: usize, f: impl Fn(f64) -> Vec3) -> Result<Vec<Vec3>, TooMany> {
    limit(points)?;
    let last = points.saturating_sub(1).max(1);
    Ok((0..points).map(|i| f(frac(i, last))).collect())
}

/// Part of a horizontal circle, from `from` to `to` degrees (0 is `+x`, 90 is `+z`).
///
/// # Errors
/// [`TooMany`] when `points` is over [`MAX_POINTS`].
pub fn arc(
    center: Vec3,
    radius: f64,
    from: f64,
    to: f64,
    points: usize,
) -> Result<Vec<Vec3>, TooMany> {
    sample(points, |t| {
        center + ring(radius, (from + (to - from) * t).to_radians(), 0.0)
    })
}

/// The lines through `corners` in order, points at most `spacing` apart. A
/// corner shared by two lines is yielded once. Repeat the first corner to
/// close the figure.
///
/// # Errors
/// [`TooMany`] when the figure needs more than [`MAX_POINTS`] points, or
/// `spacing` is not a positive number.
pub fn polyline(corners: &[Vec3], spacing: f64) -> Result<Vec<Vec3>, TooMany> {
    let mut out: Vec<Vec3> = corners.first().copied().into_iter().collect();
    for pair in corners.windows(2) {
        if let [a, b] = pair {
            out.extend(super::line(*a, *b, spacing)?.into_iter().skip(1));
            limit(out.len())?;
        }
    }
    Ok(out)
}

/// A Bézier curve with any number of control points (de Casteljau). It
/// starts at the first and ends at the last.
///
/// # Errors
/// [`TooMany`] when `points` or the controls are over their limits (at most
/// 32 controls).
pub fn bezier(controls: &[Vec3], points: usize) -> Result<Vec<Vec3>, TooMany> {
    if controls.len() > 32 {
        return Err(TooMany { points: usize::MAX });
    }
    let mut out = sample(points, |t| {
        let mut p = controls.to_vec();
        for n in (1..p.len()).rev() {
            for i in 0..n {
                p[i] = p[i].lerp(p[i + 1], t);
            }
        }
        p.first().copied().unwrap_or_default()
    })?;
    if controls.is_empty() {
        out.clear();
    }
    Ok(out)
}

/// A smooth curve through every knot (Catmull-Rom), `per_segment` points
/// between two knots.
///
/// # Errors
/// [`TooMany`] when the curve needs more than [`MAX_POINTS`] points.
pub fn spline(knots: &[Vec3], per_segment: usize) -> Result<Vec<Vec3>, TooMany> {
    let segments = knots.len().saturating_sub(1);
    limit(segments.saturating_mul(per_segment).saturating_add(1))?;
    let at = |i: usize| knots.get(i.min(segments)).copied().unwrap_or_default();
    let mut out = Vec::new();
    for s in 0..segments {
        let (p0, p1, p2, p3) = (at(s.saturating_sub(1)), at(s), at(s + 1), at(s + 2));
        out.extend((0..per_segment).map(|i| {
            let t = frac(i, per_segment);
            let (t2, t3) = (t * t, t * t * t);
            (p1 * 2.0
                + (p2 - p0) * t
                + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2
                + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * t3)
                * 0.5
        }));
    }
    out.extend(knots.last().copied());
    Ok(out)
}

/// The outline of a star with `tips` tips, `per_edge` points on each edge.
///
/// # Errors
/// [`TooMany`] when `2 * tips * per_edge` is over [`MAX_POINTS`].
pub fn star(
    center: Vec3,
    outer: f64,
    inner: f64,
    tips: usize,
    per_edge: usize,
) -> Result<Vec<Vec3>, TooMany> {
    let corners = tips.saturating_mul(2);
    limit(corners.saturating_mul(per_edge))?;
    let corner = |k: usize| {
        let r = if k.is_multiple_of(2) { outer } else { inner };
        center + ring(r, frac(k, corners) * TAU, 0.0)
    };
    let mut out = Vec::with_capacity(corners * per_edge);
    for k in 0..corners {
        let (a, b) = (corner(k), corner((k + 1) % corners));
        out.extend((0..per_edge).map(|i| a.lerp(b, frac(i, per_edge))));
    }
    Ok(out)
}

/// A flat spiral that goes from `inner` to `outer` radius in `turns` turns.
///
/// # Errors
/// [`TooMany`] when `points` is over [`MAX_POINTS`].
pub fn spiral(
    center: Vec3,
    inner: f64,
    outer: f64,
    turns: f64,
    points: usize,
) -> Result<Vec<Vec3>, TooMany> {
    sample(points, |t| {
        center + ring(inner + (outer - inner) * t, t * turns * TAU, 0.0)
    })
}

/// An upright heart in the `x`/`y` plane, about `2 * size` blocks wide.
///
/// # Errors
/// [`TooMany`] when `points` is over [`MAX_POINTS`].
pub fn heart(center: Vec3, size: f64, points: usize) -> Result<Vec<Vec3>, TooMany> {
    limit(points)?;
    Ok((0..points)
        .map(|i| {
            let a = frac(i, points) * TAU;
            let x = 16.0 * libm::pow(libm::sin(a), 3.0);
            let y = 13.0 * libm::cos(a)
                - 5.0 * libm::cos(2.0 * a)
                - 2.0 * libm::cos(3.0 * a)
                - libm::cos(4.0 * a);
            center + Vec3::new(x, y, 0.0) * (size / 16.0)
        })
        .collect())
}

/// A flat rose curve `r = cos(k·a)`: `k` petals when `k` is odd, `2k` when even.
///
/// # Errors
/// [`TooMany`] when `points` is over [`MAX_POINTS`].
pub fn rose(center: Vec3, radius: f64, k: u32, points: usize) -> Result<Vec<Vec3>, TooMany> {
    limit(points)?;
    Ok((0..points)
        .map(|i| {
            let a = frac(i, points) * TAU;
            center + ring(radius * libm::cos(f64::from(k) * a), a, 0.0)
        })
        .collect())
}

/// A 3D Lissajous figure: `sin` waves of the given frequencies on each axis,
/// with amplitudes `size`.
///
/// # Errors
/// [`TooMany`] when `points` is over [`MAX_POINTS`].
pub fn lissajous(
    center: Vec3,
    size: Vec3,
    [fx, fy, fz]: [f64; 3],
    points: usize,
) -> Result<Vec<Vec3>, TooMany> {
    limit(points)?;
    Ok((0..points)
        .map(|i| {
            let a = frac(i, points) * TAU;
            center
                + Vec3::new(
                    size.x * libm::sin(fx * a),
                    size.y * libm::sin(fy * a + TAU / 4.0),
                    size.z * libm::sin(fz * a),
                )
        })
        .collect())
}

/// A jagged bolt from `from` to `to`: `kinks` random bends of at most
/// `jitter` blocks, points at most `spacing` apart. The same `seed` gives
/// the same bolt; change it each tick and the bolt crackles.
///
/// # Errors
/// [`TooMany`] as for [`polyline`].
pub fn lightning(
    from: Vec3,
    to: Vec3,
    kinks: usize,
    jitter: f64,
    spacing: f64,
    seed: u64,
) -> Result<Vec<Vec3>, TooMany> {
    limit(kinks.saturating_add(2).min(MAX_POINTS + 1))?;
    let corners: Vec<Vec3> = (0..=kinks.saturating_add(1))
        .map(|i| {
            let p = from.lerp(to, frac(i, kinks + 1));
            if i == 0 || i == kinks + 1 {
                return p;
            }
            let off = |axis: u64| unit(seed, i as u64, axis) * 2.0 - 1.0;
            p + Vec3::new(off(0), off(1), off(2)) * jitter
        })
        .collect();
    polyline(&corners, spacing)
}
