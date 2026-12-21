//! The four merge rules. All are pure: they take decisions and return a
//! result and an outcome for each decision, and know no plugin runtime.

mod pipeline;
mod set_ops;
mod value;
mod veto;

pub use pipeline::{Step, pipeline};
pub use set_ops::{SetOp, SetResult, set_ops};
pub use value::{Modifiers, ValueOp, ValueResult, value};
pub use veto::{VetoOp, VetoResult, veto};

/// Rounds toward zero and saturates to `min..=max`: how a number that a
/// modifier computed in `f64` becomes an integer field.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    reason = "the value is cut to the field's range, inside i64, before the cast"
)]
pub fn to_int(x: f64, min: i64, max: i64) -> i64 {
    if x.is_nan() {
        return 0.clamp(min, max);
    }
    let t = libm::trunc(x);
    // 2^63 is the first f64 above i64::MAX.
    if t >= 9_223_372_036_854_776_000.0 {
        max
    } else if t <= -9_223_372_036_854_776_000.0 {
        min
    } else {
        (t as i64).clamp(min, max)
    }
}

/// An integer as `f64` for a modifier. Fields are 32-bit in practice, so no
/// digit is lost.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    reason = "event integer fields are at most 32 bits wide"
)]
pub const fn to_f64(x: i64) -> f64 {
    x as f64
}
