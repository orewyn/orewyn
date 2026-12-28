//! Java's number conversions under Java's names (JLS 5.1.2, 5.1.3), and the two conversions
//! between Java's `int` and Rust's `usize`. The generator converts only through these, `From`
//! and `cast_signed`/`cast_unsigned`, so every conversion that can lose something is named here.
//! Rust's `as` between numbers does what Java's cast does: integers keep their low bits, floats
//! saturate toward zero with NaN as 0, and rounding to a float is to the nearest.

pub(crate) use orewyn_random::java::{count, i2f, index, l2d, l2i};

/// `(short) int`: the low 16 bits.
#[expect(clippy::cast_possible_truncation, reason = "Java keeps the low bits")]
#[inline]
pub(crate) const fn i2s(v: i32) -> i16 {
    v as i16
}

/// `(float) double`: the nearest float.
#[expect(
    clippy::cast_possible_truncation,
    reason = "Java rounds to the nearest"
)]
#[inline]
#[must_use]
pub const fn d2f(v: f64) -> f32 {
    v as f32
}

/// `(int) float`: toward zero, saturating, NaN as 0.
#[expect(clippy::cast_possible_truncation, reason = "Java saturates")]
#[inline]
pub(crate) const fn f2i(v: f32) -> i32 {
    v as i32
}

/// `(int) double`: toward zero, saturating, NaN as 0.
#[expect(clippy::cast_possible_truncation, reason = "Java saturates")]
#[inline]
#[must_use]
pub const fn d2i(v: f64) -> i32 {
    v as i32
}

/// `(long) double`: toward zero, saturating, NaN as 0.
#[expect(clippy::cast_possible_truncation, reason = "Java saturates")]
#[inline]
pub(crate) const fn d2l(v: f64) -> i64 {
    v as i64
}

/// An unsigned 64-bit number from the data that indexes or counts. One that does not fit
/// saturates, so it stays out of bounds.
#[inline]
pub(crate) fn wide_index(v: u64) -> usize {
    usize::try_from(v).unwrap_or(usize::MAX)
}

/// The low 8 bits of an index into a table of at most 256 entries.
#[inline]
pub(crate) const fn low_byte(v: usize) -> u8 {
    v.to_le_bytes()[0]
}

#[cfg(test)]
mod tests;
