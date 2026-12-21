//! The volume path of a [`Sampler`]: `DensitySampler.sampleVolume`.
//!
//! It fills a buffer for every point of a [`Volume`]. Some functions round differently from
//! the point path (noise uses the batch path, `mul` does not skip a zero), so this is a port
//! of its own and not a loop over `sample_value`.

use super::java_float::{clamp, lerp};
use super::sampler::{Binary, Sampler, unary};
use crate::noise::Noise;
use crate::volume::Volume;

fn buffer(volume: &Volume) -> Vec<f32> {
    vec![0.0; volume.size()]
}

impl Sampler {
    /// Fills `out` (laid out by `volume`) with the value at every point of the volume.
    ///
    /// # Panics
    /// If `out` is shorter than the volume.
    pub fn sample_volume(&self, out: &mut [f32], volume: &Volume) {
        match self {
            Self::Constant(v) => out.fill(*v),
            Self::Noise { .. } | Self::ShiftB(_) => self.noise_volume(out, volume),
            Self::ConstMul(i, c) => each(i, out, volume, |v| v * c),
            Self::ConstAdd(i, c) => each(i, out, volume, |v| v + c),
            Self::ConstSub(c, i) => each(i, out, volume, |v| c - v),
            Self::ConstDiv(c, i) => each(i, out, volume, |v| c / v),
            Self::ConstMin(i, c) => each(i, out, volume, |v| if *c < v { *c } else { v }),
            Self::ConstMax(i, c) => each(i, out, volume, |v| if *c > v { *c } else { v }),
            Self::Unary(op, i) => each(i, out, volume, |v| unary(*op, v)),
            Self::Clamp(i, lo, hi) => each(i, out, volume, |v| clamp(v, *lo, *hi)),
            Self::Binary(op, l, r) => binary_volume(*op, l, r, out, volume),
            Self::RangeChoice { .. } => self.range_choice_volume(out, volume),
            Self::Lerp(alpha, first, second) => {
                alpha.sample_volume(out, volume);
                let (mut f, mut s) = (buffer(volume), buffer(volume));
                first.sample_volume(&mut f, volume);
                second.sample_volume(&mut s, volume);
                for (i, o) in out.iter_mut().enumerate().take(volume.size()) {
                    *o = if *o == 0.0 {
                        f[i]
                    } else if *o == 1.0 {
                        s[i]
                    } else {
                        lerp(*o, f[i], s[i])
                    };
                }
            }
            Self::Gradient(g) => each_point(out, volume, |x, y, z| g.sample(x, y, z)),
            Self::Spline(s) => s.sample_volume(out, volume),
            Self::IntervalSelect(s) => s.sample_volume(out, volume),
            Self::FindTop(f) => f.sample_volume(out, volume),
            Self::SliceY(input, at) => slice_y(input, *at, out, volume),
            Self::Upscale(u) => u.sample_volume(out, volume),
            Self::EndIslands(e) => e.sample_volume(out, volume),
            Self::DistanceToPoint(..) => {
                each_point(out, volume, |x, y, z| self.sample_value(x, y, z));
            }
        }
    }

    fn noise_volume(&self, out: &mut [f32], volume: &Volume) {
        match self {
            Self::Noise {
                noise,
                xz_scale,
                y_scale,
                shifts,
            } => {
                if shifts.iter().all(Option::is_none) {
                    out[..volume.size()].fill(0.0);
                    noise.add_to_volume(out, volume, *xz_scale, *y_scale, 1.0);
                    return;
                }
                let shift = |s: &Option<Box<Sampler>>| {
                    s.as_ref().map(|s| {
                        let mut b = buffer(volume);
                        s.sample_volume(&mut b, volume);
                        b
                    })
                };
                let [sx, sy, sz] = [shift(&shifts[0]), shift(&shifts[1]), shift(&shifts[2])];
                let at =
                    |s: &Option<Vec<f32>>, i: usize| s.as_ref().map_or(0.0, |b| f64::from(b[i]));
                let mut i = 0;
                for x in 0..volume.size_x {
                    for z in 0..volume.size_z {
                        for y in 0..volume.size_y {
                            let px = f64::from(volume.block_x(x)) * xz_scale + at(&sx, i);
                            let py = f64::from(volume.block_y(y)) * y_scale + at(&sy, i);
                            let pz = f64::from(volume.block_z(z)) * xz_scale + at(&sz, i);
                            out[i] = noise.get3(px, py, pz);
                            i += 1;
                        }
                    }
                }
            }
            Self::ShiftB(noise) => {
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
                let mut b = buffer(&t);
                noise.add_to_volume(&mut b, &t, 0.25, 0.25, 4.0);
                for x in 0..volume.size_x {
                    for z in 0..volume.size_z {
                        let start = volume.index(x, 0, z);
                        out[start..start + volume.size_y].fill(b[t.index(z, x, 0)]);
                    }
                }
            }
            _ => {}
        }
    }

    fn range_choice_volume(&self, out: &mut [f32], volume: &Volume) {
        let Self::RangeChoice {
            input,
            min,
            max,
            inside,
            outside,
        } = self
        else {
            return;
        };
        let mut chooser = buffer(volume);
        input.sample_volume(&mut chooser, volume);
        let in_range = |v: f32| v >= *min && v < *max;
        let first = in_range(chooser[0]);
        let (primary, other) = if first {
            (inside, outside)
        } else {
            (outside, inside)
        };
        primary.sample_volume(out, volume);
        if chooser.iter().all(|v| in_range(*v) == first) {
            return;
        }
        let mut b = buffer(volume);
        other.sample_volume(&mut b, volume);
        for (i, v) in chooser.iter().enumerate() {
            if in_range(*v) != first {
                out[i] = b[i];
            }
        }
    }
}

/// Samples the input, then maps every value.
fn each(input: &Sampler, out: &mut [f32], volume: &Volume, f: impl Fn(f32) -> f32) {
    input.sample_volume(out, volume);
    for v in &mut out[..volume.size()] {
        *v = f(*v);
    }
}

/// Fills the buffer with a function of the block position.
fn each_point(out: &mut [f32], volume: &Volume, f: impl Fn(i32, i32, i32) -> f32) {
    let mut i = 0;
    for x in 0..volume.size_x {
        for z in 0..volume.size_z {
            for y in 0..volume.size_y {
                out[i] = f(volume.block_x(x), volume.block_y(y), volume.block_z(z));
                i += 1;
            }
        }
    }
}

fn binary_volume(op: Binary, left: &Sampler, right: &Sampler, out: &mut [f32], volume: &Volume) {
    left.sample_volume(out, volume);
    let mut r = buffer(volume);
    right.sample_volume(&mut r, volume);
    for (o, r) in out.iter_mut().zip(r) {
        *o = match op {
            Binary::Add => *o + r,
            Binary::Sub => *o + -r,
            Binary::Mul => *o * r,
            Binary::Div => *o / r,
            Binary::Min => {
                if r < *o {
                    r
                } else {
                    *o
                }
            }
            Binary::Max => {
                if r > *o {
                    r
                } else {
                    *o
                }
            }
        };
    }
}

/// `SliceFunction.YSampler`.
fn slice_y(input: &Sampler, at: i32, out: &mut [f32], volume: &Volume) {
    if volume.size_y == 1 && volume.min_y == at {
        input.sample_volume(out, volume);
        return;
    }
    let flat = Volume {
        size_y: 1,
        min_y: at,
        ..*volume
    };
    let mut b = buffer(&flat);
    input.sample_volume(&mut b, &flat);
    for (i, v) in b.iter().enumerate() {
        out[i * volume.size_y..(i + 1) * volume.size_y].fill(*v);
    }
}
