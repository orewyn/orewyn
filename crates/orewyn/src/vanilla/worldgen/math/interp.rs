//! The `Mth` helpers that noise uses, on `f32` as vanilla does. The blends also take SIMD
//! vectors of `f32`, so that the noise kernels share their order of operations.

use crate::vanilla::worldgen::math::java;
use std::ops::{Add, Mul, Sub};

/// `Mth.floor(double)`: `(int) Math.floor(v)`, saturating like Java's cast.
#[must_use]
pub fn floor(v: f64) -> i32 {
    // The cast rounds toward zero and saturates. Without a call to libm, unlike `f64::floor`.
    let i = java::d2i(v);
    i.saturating_sub(i32::from(v < f64::from(i)))
}

/// `Mth.lerp(alpha, p0, p1)` on floats.
#[must_use]
pub fn lerp<T>(alpha: T, p0: T, p1: T) -> T
where
    T: Copy + Add<Output = T> + Sub<Output = T> + Mul<Output = T>,
{
    p0 + alpha * (p1 - p0)
}

/// Bilinear interpolation on floats.
#[must_use]
pub fn lerp2<T>(a1: T, a2: T, x00: T, x10: T, x01: T, x11: T) -> T
where
    T: Copy + Add<Output = T> + Sub<Output = T> + Mul<Output = T>,
{
    lerp(a2, lerp(a1, x00, x10), lerp(a1, x01, x11))
}

/// Trilinear interpolation on floats.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "the eight corners and three alphas are vanilla's signature"
)]
pub fn lerp3<T>(
    a1: T,
    a2: T,
    a3: T,
    x000: T,
    x100: T,
    x010: T,
    x110: T,
    x001: T,
    x101: T,
    x011: T,
    x111: T,
) -> T
where
    T: Copy + Add<Output = T> + Sub<Output = T> + Mul<Output = T>,
{
    lerp(
        a3,
        lerp2(a1, a2, x000, x100, x010, x110),
        lerp2(a1, a2, x001, x101, x011, x111),
    )
}

/// `Mth.smoothstep(x)` on floats: `6x^5 - 15x^4 + 10x^3`.
#[must_use]
pub fn smoothstep(x: f32) -> f32 {
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

/// `Math.pow(2.0, n)` for `-1022 <= n <= 1023`, exact.
#[must_use]
pub fn pow2(n: i32) -> f64 {
    f64::from_bits(u64::from((1023 + n.clamp(-1022, 1023)).cast_unsigned()) << 52)
}
