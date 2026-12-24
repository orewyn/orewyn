//! The `Mth` helpers the aquifer uses, on doubles.

use crate::vanilla::worldgen::math::java;

pub(super) fn floor(v: f32) -> i32 {
    java::d2i(f64::from(v).floor())
}

/// `Mth.lerp` on doubles.
fn lerp(a: f64, p0: f64, p1: f64) -> f64 {
    p0 + a * (p1 - p0)
}

/// `Mth.map`.
pub(super) fn map(v: f64, from_min: f64, from_max: f64, to_min: f64, to_max: f64) -> f64 {
    lerp((v - from_min) / (from_max - from_min), to_min, to_max)
}

/// `Mth.clampedMap`.
pub(super) fn clamped_map(v: f64, from_min: f64, from_max: f64, to_min: f64, to_max: f64) -> f64 {
    let f = (v - from_min) / (from_max - from_min);
    if f < 0.0 {
        to_min
    } else if f > 1.0 {
        to_max
    } else {
        lerp(f, to_min, to_max)
    }
}
