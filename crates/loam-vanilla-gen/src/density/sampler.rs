//! The compiled form of a density function.

use std::sync::Arc;

use super::end::{EndIslands, Metric};
use super::gradient::Gradient;
use super::java_float::{clamp, lerp, max, min, signum};
use super::misc::{FindTop, IntervalSelect};
use super::spline::Spline;
use super::upscale::Upscale;
use crate::noise::{Noise, NoiseStack};

/// A unary operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unary {
    /// `abs`.
    Abs,
    /// `square`.
    Square,
    /// `cube`.
    Cube,
    /// `sqrt`.
    Sqrt,
    /// `half_negative`.
    HalfNegative,
    /// `quarter_negative`.
    QuarterNegative,
    /// `reciprocal`.
    Reciprocal,
    /// `negate`.
    Negate,
    /// `squeeze`.
    Squeeze,
    /// `sign`.
    Sign,
}

/// A binary operator, with the special cases that vanilla compiles for constants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binary {
    /// `left + right`.
    Add,
    /// `left - right`.
    Sub,
    /// `left * right`, 0 when `left` is 0.
    Mul,
    /// `left / right`, 0 when `left` is 0.
    Div,
    /// `Math.min`.
    Min,
    /// `Math.max`.
    Max,
}

/// A compiled density function: `sample_value` is vanilla's `DensitySampler.sampleValue`.
#[derive(Clone)]
pub enum Sampler {
    /// A constant.
    Constant(f32),
    /// A noise at scaled coordinates, with optional shifts of X, Y and Z.
    Noise {
        /// The noise.
        noise: Arc<NoiseStack>,
        /// Scale of X and Z.
        xz_scale: f64,
        /// Scale of Y.
        y_scale: f64,
        /// The shift samplers of X, Y and Z, as present.
        shifts: [Option<Box<Sampler>>; 3],
    },
    /// `shift_b`: the noise with X and Z swapped.
    ShiftB(Arc<NoiseStack>),
    /// `ConstMulSampler`: `input * factor`.
    ConstMul(Box<Sampler>, f32),
    /// `ConstAddSampler`: `input + constant`.
    ConstAdd(Box<Sampler>, f32),
    /// `ConstSubSampler`: `constant - input`.
    ConstSub(f32, Box<Sampler>),
    /// `ConstDivSampler`: `constant / input`.
    ConstDiv(f32, Box<Sampler>),
    /// `ConstMinSampler`.
    ConstMin(Box<Sampler>, f32),
    /// `ConstMaxSampler`.
    ConstMax(Box<Sampler>, f32),
    /// A binary operator on two samplers.
    Binary(Binary, Box<Sampler>, Box<Sampler>),
    /// A unary operator.
    Unary(Unary, Box<Sampler>),
    /// `clamp`.
    Clamp(Box<Sampler>, f32, f32),
    /// `range_choice`.
    RangeChoice {
        /// The input.
        input: Box<Sampler>,
        /// Inclusive lower bound.
        min: f32,
        /// Exclusive upper bound.
        max: f32,
        /// The value inside the range.
        inside: Box<Sampler>,
        /// The value outside the range.
        outside: Box<Sampler>,
    },
    /// `gradient`.
    Gradient(Gradient),
    /// `spline`.
    Spline(Box<Spline>),
    /// `interval_select`.
    IntervalSelect(Box<IntervalSelect>),
    /// `find_top_surface` (without its slice).
    FindTop(Box<FindTop>),
    /// `SliceFunction.YSampler`: the input at a fixed Y.
    SliceY(Box<Sampler>, i32),
    /// `upscale`.
    Upscale(Box<Upscale>),
    /// `lerp`.
    Lerp(Box<Sampler>, Box<Sampler>, Box<Sampler>),
    /// `end_outer_islands`.
    EndIslands(EndIslands),
    /// `distance_to_point`: the point and the metric.
    DistanceToPoint([i32; 3], Metric),
}

impl Sampler {
    /// The value at a block position.
    #[must_use]
    pub fn sample_value(&self, x: i32, y: i32, z: i32) -> f32 {
        match self {
            Self::Constant(v) => *v,
            Self::Noise {
                noise,
                xz_scale,
                y_scale,
                shifts,
            } => {
                let shift = |s: &Option<Box<Sampler>>| {
                    s.as_ref()
                        .map_or(0.0, |s| f64::from(s.sample_value(x, y, z)))
                };
                let (sx, sy, sz) = (shift(&shifts[0]), shift(&shifts[1]), shift(&shifts[2]));
                let px = f64::from(x) * xz_scale + sx;
                let py = f64::from(y) * y_scale + sy;
                let pz = f64::from(z) * xz_scale + sz;
                noise.get3(px, py, pz)
            }
            Self::ShiftB(noise) => noise.get3(f64::from(z) * 0.25, f64::from(x) * 0.25, 0.0) * 4.0,
            Self::ConstMul(i, c) => i.sample_value(x, y, z) * c,
            Self::ConstAdd(i, c) => i.sample_value(x, y, z) + c,
            Self::ConstSub(c, i) => c - i.sample_value(x, y, z),
            Self::ConstDiv(c, i) => c / i.sample_value(x, y, z),
            Self::ConstMin(i, c) => min(i.sample_value(x, y, z), *c),
            Self::ConstMax(i, c) => max(i.sample_value(x, y, z), *c),
            Self::Binary(op, l, r) => binary_value(*op, l, r, x, y, z),
            Self::Unary(op, i) => unary(*op, i.sample_value(x, y, z)),
            Self::Clamp(i, lo, hi) => clamp(i.sample_value(x, y, z), *lo, *hi),
            Self::RangeChoice {
                input,
                min,
                max,
                inside,
                outside,
            } => {
                let v = input.sample_value(x, y, z);
                if v >= *min && v < *max {
                    inside.sample_value(x, y, z)
                } else {
                    outside.sample_value(x, y, z)
                }
            }
            Self::IntervalSelect(i) => i.sample_value(x, y, z),
            Self::FindTop(f) => f.sample_value(x, y, z),
            Self::SliceY(i, at) => i.sample_value(x, *at, z),
            Self::Upscale(u) => u.sample_value(x, y, z),
            Self::Gradient(g) => g.sample(x, y, z),
            Self::EndIslands(e) => e.sample_value(x, z),
            Self::DistanceToPoint([px, py, pz], metric) => {
                metric.compute((px - x) as f32, (py - y) as f32, (pz - z) as f32)
            }
            Self::Spline(s) => s.sample(x, y, z),
            Self::Lerp(alpha, first, second) => {
                let a = alpha.sample_value(x, y, z);
                if a == 0.0 {
                    first.sample_value(x, y, z)
                } else if a == 1.0 {
                    second.sample_value(x, y, z)
                } else {
                    lerp(a, first.sample_value(x, y, z), second.sample_value(x, y, z))
                }
            }
        }
    }
}

pub(super) fn unary(op: Unary, v: f32) -> f32 {
    match op {
        Unary::Abs => v.abs(),
        Unary::Square => v * v,
        Unary::Cube => v * v * v,
        Unary::Sqrt => f64::from(v).sqrt() as f32,
        Unary::HalfNegative => {
            if v > 0.0 {
                v
            } else {
                v * 0.5
            }
        }
        Unary::QuarterNegative => {
            if v > 0.0 {
                v
            } else {
                v * 0.25
            }
        }
        Unary::Reciprocal => 1.0 / v,
        Unary::Negate => -v,
        Unary::Squeeze => {
            let c = clamp(v, -1.0, 1.0);
            c / 2.0 - c * c * c / 24.0
        }
        Unary::Sign => signum(v),
    }
}

fn binary_value(op: Binary, l: &Sampler, r: &Sampler, x: i32, y: i32, z: i32) -> f32 {
    let left = l.sample_value(x, y, z);
    match op {
        Binary::Add => left + r.sample_value(x, y, z),
        Binary::Sub => left - r.sample_value(x, y, z),
        Binary::Mul | Binary::Div if left == 0.0 => 0.0,
        Binary::Mul => left * r.sample_value(x, y, z),
        Binary::Div => left / r.sample_value(x, y, z),
        Binary::Min => min(left, r.sample_value(x, y, z)),
        Binary::Max => max(left, r.sample_value(x, y, z)),
    }
}
