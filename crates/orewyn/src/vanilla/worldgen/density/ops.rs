//! The arithmetic of the operators, shared by the two paths.

use super::java_float::{clamp, lerp, signum};
use super::node::{Binary, NoiseRef, Unary};
use super::volume_eval::Values;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::noise::Noise;
use crate::vanilla::worldgen::volume::Volume;

pub(super) fn unary(op: Unary, v: f32) -> f32 {
    match op {
        Unary::Abs => v.abs(),
        Unary::Square => v * v,
        Unary::Cube => v * v * v,
        Unary::Sqrt => java::d2f(f64::from(v).sqrt()),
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

/// The volume path of a binary operator, which compares as Java's ternaries.
pub(super) fn binary(op: Binary, left: &[f32], right: &[f32]) -> Values {
    left.iter()
        .zip(right)
        .map(|(&l, &r)| binary_value(op, l, r))
        .collect()
}

/// One point of [`binary`].
pub(super) fn binary_value(op: Binary, l: f32, r: f32) -> f32 {
    match op {
        Binary::Add => l + r,
        Binary::Sub => l + -r,
        Binary::Mul => l * r,
        Binary::Div => l / r,
        Binary::Min => {
            if r < l {
                r
            } else {
                l
            }
        }
        Binary::Max => {
            if r > l {
                r
            } else {
                l
            }
        }
    }
}

pub(super) fn lerp_each(alpha: &[f32], first: &[f32], second: &[f32]) -> Values {
    alpha
        .iter()
        .zip(first.iter().zip(second))
        .map(|(&a, (&f, &s))| lerp_value(a, f, s))
        .collect()
}

/// One point of [`lerp_each`].
pub(super) fn lerp_value(a: f32, first: f32, second: f32) -> f32 {
    if a == 0.0 {
        first
    } else if a == 1.0 {
        second
    } else {
        lerp(a, first, second)
    }
}

/// A buffer of a function of the block position, in the volume's index order.
pub(super) fn each_point(volume: &Volume, mut f: impl FnMut(i32, i32, i32) -> f32) -> Values {
    let mut out = Vec::with_capacity(volume.size());
    for x in 0..volume.size_x {
        for z in 0..volume.size_z {
            for y in 0..volume.size_y {
                out.push(f(volume.block_x(x), volume.block_y(y), volume.block_z(z)));
            }
        }
    }
    out.into()
}

/// A one layer buffer repeated `size_y` times up each column.
pub(super) fn repeat_layer(layer: &[f32], size_y: usize) -> Values {
    layer
        .iter()
        .flat_map(|v| std::iter::repeat_n(*v, size_y))
        .collect()
}

/// `shift_b` over a volume: the batch noise on the transposed layer, as vanilla samples it.
pub(super) fn shift_b(noise: &NoiseRef, volume: &Volume) -> Values {
    let t = Volume {
        size_x: volume.size_z,
        size_y: volume.size_x,
        size_z: 1,
        min_x: volume.min_z,
        min_y: volume.min_x,
        min_z: 0,
        step_x: volume.step_z,
        step_y: volume.step_x,
        step_z: 1,
    };
    let mut layer = vec![0.0; t.size()];
    noise.0.add_to_volume(&mut layer, &t, 0.25, 0.25, 4.0);
    let mut out = Vec::with_capacity(volume.size());
    for x in 0..volume.size_x {
        for z in 0..volume.size_z {
            out.extend(std::iter::repeat_n(layer[t.index(z, x, 0)], volume.size_y));
        }
    }
    out.into()
}
