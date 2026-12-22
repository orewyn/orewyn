//! `NoiseChunk`: the density of a chunk's volume, through the aquifer, as columns.

use super::aquifer::Aquifer;
use super::column::{Cell, NoiseColumn};
use crate::worldgen::density::{Bounds, Sampler};
use crate::worldgen::structure::Beardifier;
use crate::worldgen::volume::Volume;

/// The noise of one chunk (or one column, for `getBaseColumn`).
pub struct NoiseChunk {
    volume: Volume,
    aquifer: Aquifer,
    density: Vec<f32>,
    column_max_ys: Vec<i32>,
}

impl NoiseChunk {
    /// Samples `final_density` over `volume` and finds the top of every column.
    #[must_use]
    pub fn new(volume: Volume, final_density: &Sampler, aquifer: Aquifer) -> Self {
        Self::with_beard(volume, final_density, aquifer, None)
    }

    /// [`Self::new`], with what structures add to the density (the router's `beardifier`,
    /// which is the last term of `final_density`, so it is added after sampling).
    #[must_use]
    pub fn with_beard(
        volume: Volume,
        final_density: &Sampler,
        mut aquifer: Aquifer,
        beard: Option<&Beardifier>,
    ) -> Self {
        // With a beard the value matters everywhere, not only its sign.
        let sign_only = beard.map_or_else(|| aquifer.sign_only_above_y(), |_| i32::MAX);
        let mut density = sample_density(&volume, final_density, sign_only);
        if let Some(beard) = beard {
            add_beard(&mut density, &volume, beard);
        }
        let mut column_max_ys = vec![-1; volume.size_x * volume.size_z];
        for z in 0..volume.size_z {
            for x in 0..volume.size_x {
                column_max_ys[x + z * volume.size_x] =
                    find_column_max_y(&volume, x, z, &density, &mut aquifer);
            }
        }
        Self {
            volume,
            aquifer,
            density,
            column_max_ys,
        }
    }

    /// The volume.
    #[must_use]
    pub fn volume(&self) -> &Volume {
        &self.volume
    }

    /// The aquifer, which carved gaps also ask.
    pub fn aquifer(&mut self) -> &mut Aquifer {
        &mut self.aquifer
    }

    fn max_y(&self, x: usize, z: usize) -> i32 {
        self.column_max_ys[x + z * self.volume.size_x]
    }

    /// `maxBlockY` over all columns: the height of the volume that blocks need.
    #[must_use]
    pub fn max_block_y(&self) -> i32 {
        let top = self.column_max_ys.iter().copied().max().unwrap_or(-1);
        self.volume.min_y + top
    }

    /// `prepareColumn`: the cells of column `(x, z)`, in volume indices.
    pub fn prepare_column(&mut self, x: usize, z: usize) -> NoiseColumn {
        let v = self.volume;
        let top = self.max_y(x, z);
        let mut column = NoiseColumn::new(v.min_y, v.size_y);
        column.top_index_y = top;
        let (x_hi, x_lo) = ((x + 1).min(v.size_x - 1), x.saturating_sub(1));
        let (z_hi, z_lo) = ((z + 1).min(v.size_z - 1), z.saturating_sub(1));
        column.surface_gradient_x = self.max_y(x_hi, z) - self.max_y(x_lo, z);
        column.surface_gradient_z = self.max_y(x, z_hi) - self.max_y(x, z_lo);
        let (bx, bz) = (v.block_x(x), v.block_z(z));
        for y in 0..=top.max(-1) {
            let y = y as usize;
            let density = f64::from(self.density[v.index(x, y, z)]);
            let cell = self
                .aquifer
                .compute_substance(bx, v.block_y(y), bz, density);
            if !cell.is_plain_air() {
                if cell != Cell::Solid && self.aquifer.should_schedule_fluid_update() {
                    column.fluid_updates[y] = true;
                }
                column.cells[y] = cell;
            }
        }
        column
    }
}

/// Bounds are asked for layers of this height, the overworld's cell.
const LAYER: usize = 8;

/// The number of blocks from the bottom of `volume` that need their density. Above them it
/// is nowhere positive, and the aquifer only reads the sign.
fn height_to_sample(volume: &Volume, final_density: &Sampler, sign_only_above_y: i32) -> usize {
    let mut bounds = Bounds::without_noise_samples(final_density.clone(), *volume);
    let mut height = volume.size_y;
    while height >= LAYER {
        let y = volume.block_y(height - LAYER);
        let layer = Volume::new(
            [volume.size_x, LAYER, volume.size_z],
            [volume.min_x, y, volume.min_z],
        );
        if y <= sign_only_above_y || bounds.upper(&layer) > 0.0 {
            break;
        }
        height -= LAYER;
    }
    height
}

/// Adds what the structures around the chunk add to the density.
fn add_beard(density: &mut [f32], volume: &Volume, beard: &Beardifier) {
    for x in 0..volume.size_x {
        for z in 0..volume.size_z {
            for y in 0..volume.size_y {
                density[volume.index(x, y, z)] +=
                    beard.sample(volume.block_x(x), volume.block_y(y), volume.block_z(z));
            }
        }
    }
}

/// `final_density` over `volume`; where only the sign matters and is known, -1.
fn sample_density(volume: &Volume, final_density: &Sampler, sign_only_above_y: i32) -> Vec<f32> {
    // The interpolation and the bounds work on blocks.
    let height = if volume.step_y == 1 {
        height_to_sample(volume, final_density, sign_only_above_y)
    } else {
        volume.size_y
    };
    let mut density = vec![-1.0; volume.size()];
    if height == 0 {
        return density;
    }
    let lower = Volume {
        size_y: height,
        ..*volume
    };
    let mut values = vec![0.0; lower.size()];
    final_density.sample_volume(&mut values, &lower);
    for x in 0..volume.size_x {
        for z in 0..volume.size_z {
            let (to, from) = (volume.index(x, 0, z), lower.index(x, 0, z));
            density[to..to + height].copy_from_slice(&values[from..from + height]);
        }
    }
    density
}

fn find_column_max_y(
    volume: &Volume,
    x: usize,
    z: usize,
    density: &[f32],
    aquifer: &mut Aquifer,
) -> i32 {
    let (bx, bz) = (volume.block_x(x), volume.block_z(z));
    for y in (0..volume.size_y).rev() {
        let d = f64::from(density[volume.index(x, y, z)]);
        if !aquifer
            .compute_substance(bx, volume.block_y(y), bz, d)
            .is_plain_air()
        {
            return y as i32;
        }
    }
    -1
}
