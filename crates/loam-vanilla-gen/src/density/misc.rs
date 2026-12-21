//! `interval_select` and `find_top_surface`.

use super::sampler::Sampler;
use crate::math::floor;
use crate::volume::Volume;

/// `IntervalSelectFunction`: picks one of several functions by which interval the input is in.
#[derive(Clone)]
pub struct IntervalSelect {
    pub(super) input: Sampler,
    pub(super) thresholds: Vec<f32>,
    pub(super) samplers: Vec<Sampler>,
}

impl IntervalSelect {
    /// `selectSamplerIndex`.
    pub(super) fn select(&self, input: f32) -> usize {
        for (i, t) in self.thresholds.iter().enumerate() {
            if input < *t {
                return i;
            }
        }
        self.samplers.len() - 1
    }

    pub(super) fn sample_value(&self, x: i32, y: i32, z: i32) -> f32 {
        let input = self.input.sample_value(x, y, z);
        self.samplers[self.select(input)].sample_value(x, y, z)
    }

    /// The volume path: each sampler is sampled as a volume only if some point selects it.
    pub(super) fn sample_volume(&self, out: &mut [f32], volume: &Volume) {
        let n = volume.size();
        let mut input = vec![0.0_f32; n];
        self.input.sample_volume(&mut input, volume);
        let picks: Vec<usize> = input.iter().map(|v| self.select(*v)).collect();
        let mut buffers: Vec<Option<Vec<f32>>> = vec![None; self.samplers.len()];
        for (i, pick) in picks.iter().enumerate() {
            let b = buffers[*pick].get_or_insert_with(|| {
                let mut b = vec![0.0_f32; n];
                self.samplers[*pick].sample_volume(&mut b, volume);
                b
            });
            out[i] = b[i];
        }
    }
}

/// `FindTopSurfaceFunction.Sampler`: the highest probe Y (in steps of `cell_height`) where
/// the density is positive, starting under the upper bound.
#[derive(Clone)]
pub struct FindTop {
    pub(super) density: Sampler,
    pub(super) upper_bound: Sampler,
    pub(super) lower_bound: i32,
    pub(super) cell_height: i32,
}

impl FindTop {
    pub(super) fn sample_value(&self, x: i32, y: i32, z: i32) -> f32 {
        let upper = self.upper_bound.sample_value(x, y, z);
        self.find_surface_from(x, z, upper) as f32
    }

    /// The volume path: needs `size_y` of 1, as vanilla's; other shapes take the point path.
    pub(super) fn sample_volume(&self, out: &mut [f32], volume: &Volume) {
        let n = volume.size();
        self.upper_bound.sample_volume(out, volume);
        if volume.size_y != 1 {
            // ponytail: vanilla throws for size_y != 1; the point path is the same value.
            let mut i = 0;
            for x in 0..volume.size_x {
                for z in 0..volume.size_z {
                    for y in 0..volume.size_y {
                        out[i] = self.sample_value(
                            volume.block_x(x),
                            volume.block_y(y),
                            volume.block_z(z),
                        );
                        i += 1;
                    }
                }
            }
            return;
        }
        let mut i = 0;
        for x in 0..volume.size_x {
            for z in 0..volume.size_z {
                out[i] =
                    self.find_surface_from(volume.block_x(x), volume.block_z(z), out[i]) as f32;
                i += 1;
            }
        }
        debug_assert_eq!(i, n);
    }

    pub(super) fn find_surface_from(&self, x: i32, z: i32, upper_bound: f32) -> i32 {
        let top = floor(f64::from(upper_bound / self.cell_height as f32)) * self.cell_height;
        if top <= self.lower_bound {
            return self.lower_bound;
        }
        let mut probe = top;
        while probe >= self.lower_bound {
            if self.density.sample_value(x, probe, z) > 0.0 {
                return probe;
            }
            probe -= self.cell_height;
        }
        self.lower_bound
    }
}
