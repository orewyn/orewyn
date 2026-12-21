//! `Math.min`, `Math.max` and `Math.signum` on floats, with Java's treatment of NaN and -0.0.

/// `Math.min(a, b)`.
pub(super) fn min(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        return f32::NAN;
    }
    if a == 0.0 && b == 0.0 {
        return if a.is_sign_negative() { a } else { b };
    }
    if a <= b { a } else { b }
}

/// `Math.max(a, b)`.
pub(super) fn max(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        return f32::NAN;
    }
    if a == 0.0 && b == 0.0 {
        return if a.is_sign_negative() { b } else { a };
    }
    if a >= b { a } else { b }
}

/// `Math.signum(x)`.
pub(super) fn signum(x: f32) -> f32 {
    if x == 0.0 || x.is_nan() {
        x
    } else {
        x.signum()
    }
}

/// `Math.clamp(value, min, max)`.
pub(super) fn clamp(value: f32, lo: f32, hi: f32) -> f32 {
    min(hi, max(value, lo))
}

/// `Mth.lerp(alpha, p0, p1)`.
pub(super) fn lerp(alpha: f32, p0: f32, p1: f32) -> f32 {
    p0 + alpha * (p1 - p0)
}
