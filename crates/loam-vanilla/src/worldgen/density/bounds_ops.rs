//! The bounds of the unary and binary operators.

use super::interval::Interval;
use super::node::{Binary, Unary};
use super::ops;

pub(super) fn unary(op: Unary, v: Interval) -> Interval {
    let apply = |x| ops::unary(op, x);
    match op {
        Unary::Abs => v.abs(),
        Unary::Negate => Interval::point(0.0).sub(v),
        Unary::Square => v.abs().increasing(apply),
        Unary::Cube | Unary::HalfNegative | Unary::QuarterNegative | Unary::Squeeze => {
            v.increasing(apply)
        }
        Unary::Sqrt | Unary::Reciprocal | Unary::Sign => Interval::ALL,
    }
}

pub(super) fn binary(op: Binary, l: Interval, r: Interval) -> Interval {
    match op {
        Binary::Add => l.add(r),
        Binary::Sub => l.sub(r),
        Binary::Mul => l.mul(r),
        Binary::Min => l.min(r),
        Binary::Max => l.max(r),
        Binary::Div => Interval::ALL,
    }
}
