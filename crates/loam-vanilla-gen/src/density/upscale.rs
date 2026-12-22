//! `upscale`: samples the input on a coarse grid and interpolates between the samples.
//!
//! Only the nearest neighbour and linear modes are ported; the overworld uses linear.

use super::node::Id;
use super::volume_eval::Values;
use crate::volume::Volume;

/// One axis of an upscale: its mode and cell size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Axis {
    /// Linear interpolation, else nearest neighbour.
    pub(super) linear: bool,
    /// Blocks between samples.
    pub(super) cell_size: i32,
}

impl Axis {
    fn samples_after(self) -> i32 {
        i32::from(self.linear)
    }

    fn sample_count(self) -> usize {
        1 + usize::from(self.linear)
    }

    /// `planUpsample`: how this axis samples for an output of the given range, or `None`.
    fn plan(self, out_min: i32, out_size: usize, mut out_step: i32) -> Option<Plan> {
        let size = out_size as i32;
        if size == 1 {
            out_step = self.cell_size;
        }
        let out_max = out_min + (size - 1) * out_step;
        let cell = self.cell_size;
        let min_aligned = out_min % cell == 0;
        let max_aligned = out_max % cell == 0;
        if out_step % cell == 0 && min_aligned {
            return Some(Plan {
                linear: false,
                exactly_aligned: true,
                sample_count: out_size,
                sample_min: out_min,
                sample_step: out_step,
                cell_output_count: out_size,
                min_cell_output: 0,
                cell_size: 1,
            });
        }
        if cell % out_step != 0 {
            return None;
        }
        let (min_cell, max_cell) = (out_min.div_euclid(cell), out_max.div_euclid(cell));
        let min_sample = min_cell;
        let max_sample = max_cell + (self.samples_after() - i32::from(max_aligned)).max(0);
        let min_cell_block_relative = min_cell * cell - out_min;
        let (min_cell_output, cell_size_output);
        if out_step != 1 && size != 1 {
            if min_cell_block_relative % out_step != 0 {
                return None;
            }
            min_cell_output = min_cell_block_relative / out_step;
            cell_size_output = cell / out_step;
        } else {
            min_cell_output = min_cell_block_relative;
            cell_size_output = cell;
        }
        Some(Plan {
            linear: self.linear,
            exactly_aligned: false,
            sample_count: (max_sample - min_sample + 1) as usize,
            sample_min: min_sample * cell,
            sample_step: cell,
            cell_output_count: (max_cell - min_cell + 1) as usize,
            min_cell_output,
            cell_size: cell_size_output,
        })
    }

    /// The interpolation weights for each position in a cell, as `Coefficients.computeTable`.
    pub(super) fn table(linear: bool, cell_size: i32) -> Vec<[f32; 2]> {
        (0..cell_size)
            .map(|i| {
                let alpha = i as f32 / cell_size as f32;
                if linear {
                    [1.0 - alpha, alpha]
                } else {
                    [1.0, 0.0]
                }
            })
            .collect()
    }
}

/// `Upscaler.AxisPlan`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Plan {
    pub(super) linear: bool,
    pub(super) exactly_aligned: bool,
    pub(super) sample_count: usize,
    pub(super) sample_min: i32,
    pub(super) sample_step: i32,
    pub(super) cell_output_count: usize,
    pub(super) min_cell_output: i32,
    pub(super) cell_size: i32,
}

impl Plan {
    /// The number of samples a cell takes along this axis.
    pub(super) fn sample_count_axis(self) -> usize {
        1 + usize::from(self.linear)
    }
}

/// `UpscaleFunction`.
#[derive(Debug)]
pub(super) struct Upscale {
    pub(super) input: Id,
    pub(super) axes: [Axis; 3],
}

/// `Coefficients.multiply`: the weighted sum of one or two samples.
fn multiply(c: [f32; 2], linear: bool, samples: &[f32], start: usize, stride: usize) -> f32 {
    if linear {
        c[0] * samples[start] + c[1] * samples[start + stride]
    } else {
        samples[start]
    }
}

impl Upscale {
    /// The sample points that cover `volume`, which has one block between points.
    pub(super) fn corner_grid(&self, volume: &Volume) -> Volume {
        let axis = |a: Axis, min: i32, size: usize| {
            let cell = a.cell_size;
            let first = min.div_euclid(cell);
            let last = (min + size as i32 - 1).div_euclid(cell) + 1;
            (first * cell, (last - first + 1) as usize, cell)
        };
        let [ax, ay, az] = self.axes;
        let (min_x, size_x, step_x) = axis(ax, volume.min_x, volume.size_x);
        let (min_y, size_y, step_y) = axis(ay, volume.min_y, volume.size_y);
        let (min_z, size_z, step_z) = axis(az, volume.min_z, volume.size_z);
        Volume {
            size_x,
            size_y,
            size_z,
            min_x,
            min_y,
            min_z,
            step_x,
            step_y,
            step_z,
        }
    }

    /// The samples around a block position, or `None` when it is on a sample point
    /// (`UpscaleFunction.Sampler.sampleValue`).
    pub(super) fn cell_of(&self, x: i32, y: i32, z: i32) -> Option<Volume> {
        let [ax, ay, az] = self.axes;
        let (xi, yi, zi) = (
            x.rem_euclid(ax.cell_size),
            y.rem_euclid(ay.cell_size),
            z.rem_euclid(az.cell_size),
        );
        (xi != 0 || yi != 0 || zi != 0).then(|| Volume {
            size_x: ax.sample_count(),
            size_y: ay.sample_count(),
            size_z: az.sample_count(),
            min_x: x - xi,
            min_y: y - yi,
            min_z: z - zi,
            step_x: ax.cell_size,
            step_y: ay.cell_size,
            step_z: az.cell_size,
        })
    }

    /// The value at a block position from the samples of [`Self::cell_of`].
    pub(super) fn interpolate(&self, samples: &[f32], x: i32, y: i32, z: i32) -> f32 {
        let [ax, ay, az] = self.axes;
        let weights = |a: Axis, at: i32| {
            Axis::table(a.linear, a.cell_size)[at.rem_euclid(a.cell_size) as usize]
        };
        let (wx, wy, wz) = (weights(ax, x), weights(ay, y), weights(az, z));
        let stride_z = ay.sample_count();
        let stride_x = az.sample_count() * stride_z;
        let along_x: Vec<f32> = (0..stride_x)
            .map(|i| multiply(wx, ax.linear, samples, i, stride_x))
            .collect();
        let along_z: Vec<f32> = (0..stride_z)
            .map(|i| multiply(wz, az.linear, &along_x, i, stride_z))
            .collect();
        multiply(wy, ay.linear, &along_z, 0, 1)
    }

    /// The volume path (`UpscaleFunction.Sampler.sampleVolume`).
    pub(super) fn sample_volume(
        &self,
        volume: &Volume,
        input: &mut dyn FnMut(&Volume) -> Values,
    ) -> Values {
        let [ax, ay, az] = self.axes;
        let px = ax.plan(volume.min_x, volume.size_x, volume.step_x);
        let py = ay.plan(volume.min_y, volume.size_y, volume.step_y);
        let pz = az.plan(volume.min_z, volume.size_z, volume.step_z);
        if let (Some(px), Some(py), Some(pz)) = (px, py, pz) {
            return sample_and_upscale(volume, [px, py, pz], input);
        }
        // The fallback: upscale every block of the box, then pick the points.
        let block = Volume {
            size_x: (volume.size_x - 1) * volume.step_x as usize + 1,
            size_y: (volume.size_y - 1) * volume.step_y as usize + 1,
            size_z: (volume.size_z - 1) * volume.step_z as usize + 1,
            step_x: 1,
            step_y: 1,
            step_z: 1,
            ..*volume
        };
        let plans = [
            ax.plan(block.min_x, block.size_x, 1),
            ay.plan(block.min_y, block.size_y, 1),
            az.plan(block.min_z, block.size_z, 1),
        ];
        let [Some(px), Some(py), Some(pz)] = plans else {
            return vec![0.0; volume.size()].into();
        };
        let buffer = sample_and_upscale(&block, [px, py, pz], input);
        let mut out = vec![0.0; volume.size()];
        for x in 0..volume.size_x {
            for z in 0..volume.size_z {
                for y in 0..volume.size_y {
                    let at = block.index(
                        x * volume.step_x as usize,
                        y * volume.step_y as usize,
                        z * volume.step_z as usize,
                    );
                    out[volume.index(x, y, z)] = buffer[at];
                }
            }
        }
        out.into()
    }
}

fn sample_and_upscale(
    volume: &Volume,
    plans: [Plan; 3],
    input: &mut dyn FnMut(&Volume) -> Values,
) -> Values {
    let [x, y, z] = plans;
    if x.exactly_aligned && y.exactly_aligned && z.exactly_aligned {
        return input(volume);
    }
    let cells = Volume {
        size_x: x.sample_count,
        size_y: y.sample_count,
        size_z: z.sample_count,
        min_x: x.sample_min,
        min_y: y.sample_min,
        min_z: z.sample_min,
        step_x: x.sample_step,
        step_y: y.sample_step,
        step_z: z.sample_step,
    };
    let buffer = input(&cells);
    let mut out = vec![0.0; volume.size()];
    super::upscale_fill::upscale(plans, &mut out, volume, &buffer, &cells);
    out.into()
}
