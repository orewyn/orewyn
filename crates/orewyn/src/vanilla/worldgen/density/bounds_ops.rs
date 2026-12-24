//! The bounds of each operator from the bounds of its children.

use super::interval::Interval;
use super::node::{Binary, Id, Node, Unary};
use super::ops;
use crate::vanilla::worldgen::noise::Noise;
use crate::vanilla::worldgen::volume::Volume;

/// The bounds of `node` over `cell`, where `of` bounds a child. An operator without a rule
/// here (and `upscale`, which the caller bounds by its corners) is unbounded.
pub(super) fn combine(node: &Node, cell: &Volume, mut of: impl FnMut(Id) -> Interval) -> Interval {
    match node {
        Node::Constant(v) => Interval::point(*v),
        Node::Gradient(g) => g.bounds(cell),
        Node::Noise { noise, .. } => {
            let bound = noise.0.bound();
            Interval {
                lo: -bound,
                hi: bound,
            }
            .widened()
        }
        Node::ConstAdd(i, c) => of(*i).add(Interval::point(*c)),
        Node::ConstSub(c, i) => Interval::point(*c).sub(of(*i)),
        Node::ConstMul(i, c) => of(*i).mul(Interval::point(*c)),
        Node::ConstMin(i, c) => of(*i).min(Interval::point(*c)),
        Node::ConstMax(i, c) => of(*i).max(Interval::point(*c)),
        Node::Unary(op, i) => unary(*op, of(*i)),
        Node::Clamp(i, lo, hi) => of(*i).max(Interval::point(*lo)).min(Interval::point(*hi)),
        Node::Binary(op, l, r) => binary(*op, of(*l), of(*r)),
        Node::Lerp(alpha, first, second) => {
            let a = of(*alpha);
            if a.lo >= 0.0 && a.hi <= 0.0 {
                of(*first)
            } else if a.lo >= 1.0 && a.hi <= 1.0 {
                of(*second)
            } else if a.lo >= 0.0 && a.hi <= 1.0 {
                of(*first).union(of(*second)).widened()
            } else {
                Interval::ALL
            }
        }
        Node::RangeChoice {
            input,
            min,
            max,
            inside,
            outside,
        } => {
            let chooser = of(*input);
            if chooser.lo >= *min && chooser.hi < *max {
                of(*inside)
            } else if chooser.hi < *min || chooser.lo >= *max {
                of(*outside)
            } else {
                of(*inside).union(of(*outside))
            }
        }
        _ => Interval::ALL,
    }
}

fn unary(op: Unary, v: Interval) -> Interval {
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

fn binary(op: Binary, l: Interval, r: Interval) -> Interval {
    match op {
        Binary::Add => l.add(r),
        Binary::Sub => l.sub(r),
        Binary::Mul => l.mul(r),
        Binary::Min => l.min(r),
        Binary::Max => l.max(r),
        Binary::Div => Interval::ALL,
    }
}
