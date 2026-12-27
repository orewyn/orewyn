//! The arithmetic of Java: its sine table and the few vector operations.

use std::sync::LazyLock;

const SCALE: f64 = 10_430.378_350_470_453;

/// Vanilla's sine table.
#[expect(
    clippy::cast_possible_truncation,
    reason = "Java stores the sines as floats"
)]
static SIN: LazyLock<Vec<f32>> = LazyLock::new(|| {
    let mut table: Vec<f32> = (0_u32..65_536)
        .map(|i| (f64::from(i) / SCALE).sin() as f32)
        .collect();
    for (at, exact) in [(0, 0.0), (16_384, 1.0), (32_768, 0.0), (49_152, -1.0)] {
        if let Some(v) = table.get_mut(at) {
            *v = exact;
        }
    }
    table
});

/// The entry of the table for an angle of at least 0, moved by `offset` steps.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Java casts to long and keeps the low bits"
)]
fn entry(angle: f64, offset: f64) -> f32 {
    let i = ((angle.abs() * SCALE + offset + 0.5) as i64 & 65_535) as usize;
    SIN.get(i).copied().unwrap_or(0.0)
}

/// Sine from the table.
pub(crate) fn sin(angle: f32) -> f32 {
    let v = entry(f64::from(angle), 0.0);
    if angle >= 0.0 { v } else { -v }
}

/// Cosine from the table.
pub(crate) fn cos(angle: f32) -> f32 {
    entry(f64::from(angle), 16_384.0)
}

/// `(float) (Math.PI / 180.0)`.
pub(crate) const DEGREE: f32 = 0.017_453_292;

/// The unit vector along which yaw and pitch look.
pub(crate) fn look(yaw: f32, pitch: f32) -> [f64; 3] {
    let x = pitch * DEGREE;
    let y = -yaw * DEGREE;
    let level = cos(x);
    [sin(y) * level, -sin(x), cos(y) * level].map(f64::from)
}

pub(crate) fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(crate) fn times(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

pub(crate) fn length_squared([x, y, z]: [f64; 3]) -> f64 {
    x * x + y * y + z * z
}

/// A vector that is about zero stays zero.
pub(crate) fn normalize(v: [f64; 3]) -> [f64; 3] {
    let length = length_squared(v).sqrt();
    if length < f64::from(1.0e-5_f32) {
        [0.0; 3]
    } else {
        v.map(|c| c / length)
    }
}

/// The floor of `v` as an `i32`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
pub(crate) fn floor(v: f64) -> i32 {
    v.floor() as i32
}
