//! The corners where Java's conversions differ from what one might expect.

use super::*;
use orewyn_random::java::l2f;

#[test]
fn integers_keep_their_low_bits() {
    assert_eq!(l2i(0x1_8000_0000), i32::MIN);
    assert_eq!(i2s(0x1_8000), i16::MIN);
    assert_eq!(low_byte(0x1ff), 0xff);
}

#[test]
fn floats_saturate_toward_zero() {
    assert_eq!((d2i(-1.9), d2i(f64::NAN), d2i(1e20)), (-1, 0, i32::MAX));
    assert_eq!((f2i(-1e20), d2l(-1e20)), (i32::MIN, i64::MIN));
}

#[test]
fn rounding_is_to_the_nearest() {
    assert_eq!(i2f(16_777_217).to_bits(), 16_777_216.0_f32.to_bits());
    assert_eq!(l2f(i64::MAX).to_bits(), 9.223_372e18_f32.to_bits());
    assert_eq!(d2f(0.1).to_bits(), 0.1_f32.to_bits());
}
