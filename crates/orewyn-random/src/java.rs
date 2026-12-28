//! The conversions of Java that the random sources draw through, under Java's names (JLS 5.1.2,
//! 5.1.3), and the two between Java's `int` and Rust's `usize`. `orewyn::vanilla::worldgen`
//! adds the others to them in its `math::java`.

/// `(int) long`: the low 32 bits.
#[expect(clippy::cast_possible_truncation, reason = "Java keeps the low bits")]
#[inline]
#[must_use]
pub const fn l2i(v: i64) -> i32 {
    v as i32
}

/// `(float) int`: the nearest float.
#[expect(clippy::cast_precision_loss, reason = "Java rounds to the nearest")]
#[inline]
#[must_use]
pub const fn i2f(v: i32) -> f32 {
    v as f32
}

/// `(float) long`: the nearest float.
#[expect(clippy::cast_precision_loss, reason = "Java rounds to the nearest")]
#[inline]
#[must_use]
pub const fn l2f(v: i64) -> f32 {
    v as f32
}

/// `(double) long`: the nearest double.
#[expect(clippy::cast_precision_loss, reason = "Java rounds to the nearest")]
#[inline]
#[must_use]
pub const fn l2d(v: i64) -> f64 {
    v as f64
}

/// An `int` that indexes or sizes a slice. It must not be negative: Java throws there, and
/// debug builds panic here.
#[expect(clippy::cast_sign_loss, reason = "checked to be non-negative")]
#[inline]
#[must_use]
pub const fn index(v: i32) -> usize {
    debug_assert!(v >= 0, "a negative index");
    v as usize
}

/// The length of a slice, or an index into one, as Java's `int`. Java's arrays end at
/// `i32::MAX`, so a longer one is a bug: debug builds panic.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "checked to fit"
)]
#[inline]
#[must_use]
pub const fn count(v: usize) -> i32 {
    debug_assert!(v <= i32::MAX as usize, "longer than a Java array");
    v as i32
}
