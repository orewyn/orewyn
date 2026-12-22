//! The `Mth` helpers that noise uses, on `f32` as vanilla does.

/// `Mth.floor(double)`: `(int) Math.floor(v)`, saturating like Java's cast.
#[must_use]
pub fn floor(v: f64) -> i32 {
    v.floor() as i32
}

/// `Mth.lerp(alpha, p0, p1)` on floats.
#[must_use]
pub fn lerp(alpha: f32, p0: f32, p1: f32) -> f32 {
    p0 + alpha * (p1 - p0)
}

/// `Mth.lerp2` on floats.
#[must_use]
pub fn lerp2(a1: f32, a2: f32, x00: f32, x10: f32, x01: f32, x11: f32) -> f32 {
    lerp(a2, lerp(a1, x00, x10), lerp(a1, x01, x11))
}

/// `Mth.lerp3` on floats.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "the eight corners and three alphas are vanilla's signature"
)]
pub fn lerp3(
    a1: f32,
    a2: f32,
    a3: f32,
    x000: f32,
    x100: f32,
    x010: f32,
    x110: f32,
    x001: f32,
    x101: f32,
    x011: f32,
    x111: f32,
) -> f32 {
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
    f64::from_bits(u64::from((1023 + n.clamp(-1022, 1023)) as u32) << 52)
}
