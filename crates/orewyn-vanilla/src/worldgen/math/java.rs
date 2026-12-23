//! Java's number conversions under Java's names (JLS 5.1.2, 5.1.3), and the two conversions
//! between Java's `int` and Rust's `usize`. The generator converts only through these, `From`
//! and `cast_signed`/`cast_unsigned`, so every conversion that can lose something is named here.
//! Rust's `as` between numbers does what Java's cast does: integers keep their low bits, floats
//! saturate toward zero with NaN as 0, and rounding to a float is to the nearest.

/// `(int) long`: the low 32 bits.
#[expect(clippy::cast_possible_truncation, reason = "Java keeps the low bits")]
#[inline]
pub(crate) const fn l2i(v: i64) -> i32 {
    v as i32
}

/// `(short) int`: the low 16 bits.
#[expect(clippy::cast_possible_truncation, reason = "Java keeps the low bits")]
#[inline]
pub(crate) const fn i2s(v: i32) -> i16 {
    v as i16
}

/// `(float) int`: the nearest float.
#[expect(clippy::cast_precision_loss, reason = "Java rounds to the nearest")]
#[inline]
pub(crate) const fn i2f(v: i32) -> f32 {
    v as f32
}

/// `(float) long`: the nearest float.
#[expect(clippy::cast_precision_loss, reason = "Java rounds to the nearest")]
#[inline]
pub(crate) const fn l2f(v: i64) -> f32 {
    v as f32
}

/// `(double) long`: the nearest double.
#[expect(clippy::cast_precision_loss, reason = "Java rounds to the nearest")]
#[inline]
pub(crate) const fn l2d(v: i64) -> f64 {
    v as f64
}

/// `(float) double`: the nearest float.
#[expect(
    clippy::cast_possible_truncation,
    reason = "Java rounds to the nearest"
)]
#[inline]
pub(crate) const fn d2f(v: f64) -> f32 {
    v as f32
}

/// `(int) float`: toward zero, saturating, NaN as 0.
#[expect(clippy::cast_possible_truncation, reason = "Java saturates")]
#[inline]
pub(crate) const fn f2i(v: f32) -> i32 {
    v as i32
}

/// `(long) float`: toward zero, saturating, NaN as 0.
#[expect(clippy::cast_possible_truncation, reason = "Java saturates")]
#[inline]
pub(crate) const fn f2l(v: f32) -> i64 {
    v as i64
}

/// `(int) double`: toward zero, saturating, NaN as 0.
#[expect(clippy::cast_possible_truncation, reason = "Java saturates")]
#[inline]
pub(crate) const fn d2i(v: f64) -> i32 {
    v as i32
}

/// `(long) double`: toward zero, saturating, NaN as 0.
#[expect(clippy::cast_possible_truncation, reason = "Java saturates")]
#[inline]
pub(crate) const fn d2l(v: f64) -> i64 {
    v as i64
}

/// An `int` that indexes or sizes a slice. It must not be negative: Java throws there, and
/// debug builds panic here.
#[expect(clippy::cast_sign_loss, reason = "checked to be non-negative")]
#[inline]
pub(crate) const fn index(v: i32) -> usize {
    debug_assert!(v >= 0, "a negative index");
    v as usize
}

/// An unsigned 64-bit number from the data that indexes or counts. One that does not fit
/// saturates, so it stays out of bounds.
#[inline]
pub(crate) fn wide_index(v: u64) -> usize {
    usize::try_from(v).unwrap_or(usize::MAX)
}

/// The length of a slice, or an index into one, as Java's `int`. Java's arrays end at
/// `i32::MAX`, so a longer one is a bug: debug builds panic.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "checked to fit"
)]
#[inline]
pub(crate) const fn count(v: usize) -> i32 {
    debug_assert!(v <= i32::MAX as usize, "longer than a Java array");
    v as i32
}

/// The low 8 bits of an index into a table of at most 256 entries.
#[inline]
pub(crate) const fn low_byte(v: usize) -> u8 {
    v.to_le_bytes()[0]
}

#[cfg(test)]
mod tests;
