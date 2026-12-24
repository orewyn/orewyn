//! The operators of a compiled density function. Children are indices into the [`Graph`].
//!
//! [`Graph`]: super::graph::Graph

use std::fmt;
use std::sync::Arc;

use super::end::{EndIslands, Metric};
use super::gradient::Gradient;
use super::misc::{FindTop, IntervalSelect};
use super::spline::Spline;
use super::upscale::Upscale;
use crate::vanilla::worldgen::noise::NoiseStack;

/// The index of a node in its graph. A child always has a lower index than its parent.
pub(super) type Id = usize;

/// A unary operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Unary {
    Abs,
    Square,
    Cube,
    Sqrt,
    HalfNegative,
    QuarterNegative,
    Reciprocal,
    Negate,
    Squeeze,
    Sign,
}

/// The blend functions, which read the thread's [`Blender`].
///
/// [`Blender`]: crate::vanilla::worldgen::blending::Blender
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Blend {
    /// `blend_alpha`.
    Alpha,
    /// `blend_offset`.
    Offset,
    /// `blend_density` of its input.
    Density(Id),
}

/// A binary operator, with the special cases that vanilla compiles for constants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Binary {
    Add,
    Sub,
    /// 0 when `left` is 0 on the point path.
    Mul,
    /// 0 when `left` is 0 on the point path.
    Div,
    /// `Math.min`.
    Min,
    /// `Math.max`.
    Max,
}

/// A shared noise. Its `Debug` form is its address, which is what makes two nodes equal.
#[derive(Clone)]
pub(super) struct NoiseRef(pub(super) Arc<NoiseStack>);

impl fmt::Debug for NoiseRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:p}", Arc::as_ptr(&self.0))
    }
}

/// One operator. The names follow vanilla's sampler classes.
#[derive(Debug)]
pub(super) enum Node {
    Constant(f32),
    /// A noise at scaled coordinates, with optional shifts of X, Y and Z.
    Noise {
        noise: NoiseRef,
        xz_scale: f64,
        y_scale: f64,
        shifts: [Option<Id>; 3],
    },
    /// `shift_b`: the noise with X and Z swapped.
    ShiftB(NoiseRef),
    /// `input * factor`.
    ConstMul(Id, f32),
    /// `input + constant`.
    ConstAdd(Id, f32),
    /// `constant - input`.
    ConstSub(f32, Id),
    /// `constant / input`.
    ConstDiv(f32, Id),
    ConstMin(Id, f32),
    ConstMax(Id, f32),
    Binary(Binary, Id, Id),
    Unary(Unary, Id),
    Clamp(Id, f32, f32),
    RangeChoice {
        input: Id,
        /// Inclusive lower bound.
        min: f32,
        /// Exclusive upper bound.
        max: f32,
        inside: Id,
        outside: Id,
    },
    Gradient(Gradient),
    Spline(Spline),
    IntervalSelect(IntervalSelect),
    /// `find_top_surface` (without its slice).
    FindTop(FindTop),
    /// `SliceFunction.YSampler`: the input at a fixed Y.
    SliceY(Id, i32),
    Upscale(Upscale),
    /// `lerp`: alpha, first, second.
    Lerp(Id, Id, Id),
    /// `end_outer_islands`.
    EndIslands(EndIslands),
    /// What blending with old chunks adds, only in a graph compiled for it.
    Blend(Blend),
    /// `distance_to_point`: the point and the metric.
    DistanceToPoint([i32; 3], Metric),
}
