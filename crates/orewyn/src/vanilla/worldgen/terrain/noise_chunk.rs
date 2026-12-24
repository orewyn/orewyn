//! `NoiseChunk`: the density of a chunk's volume, through the aquifer, as columns.

use super::aquifer::Aquifer;
use super::column::{Cell, NoiseColumn};
use crate::vanilla::worldgen::density::{Bounds, CellDensity, Density, Sampler};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::structure::Beardifier;
use crate::vanilla::worldgen::volume::Volume;

/// The noise of one chunk (or one column, for `getBaseColumn`).
pub struct NoiseChunk {
    volume: Volume,
    aquifer: Aquifer,
    density: CellDensity,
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
        let density = sample_density(&volume, final_density, sign_only, beard);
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

    /// `prepareColumn`: the cells of column `(x, z)`, in volume indices, into `column`,
    /// which has the height of the volume.
    pub fn prepare_column(&mut self, x: usize, z: usize, column: &mut NoiseColumn) {
        let v = self.volume;
        let top = self.max_y(x, z);
        column.reset();
        column.top_index_y = top;
        let (x_hi, x_lo) = ((x + 1).min(v.size_x - 1), x.saturating_sub(1));
        let (z_hi, z_lo) = ((z + 1).min(v.size_z - 1), z.saturating_sub(1));
        column.surface_gradient_x = self.max_y(x_hi, z) - self.max_y(x_lo, z);
        column.surface_gradient_z = self.max_y(x, z_hi) - self.max_y(x, z_lo);
        let (bx, bz) = (v.block_x(x), v.block_z(z));
        let cells = self.density.column(x, z, v.size_y);
        for (y, density) in cells.take(java::index(top + 1)) {
            let cell = match density {
                Density::Solid => Cell::Solid,
                Density::Value(d) => {
                    self.aquifer
                        .compute_substance(bx, v.block_y(y), bz, f64::from(d))
                }
            };
            if !cell.is_plain_air() {
                if cell != Cell::Solid && self.aquifer.should_schedule_fluid_update() {
                    column.fluid_updates[y] = true;
                }
                column.cells[y] = cell;
            }
        }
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

/// `final_density` over `volume`, with what the structures around it add.
fn sample_density(
    volume: &Volume,
    final_density: &Sampler,
    sign_only_above_y: i32,
    beard: Option<&Beardifier>,
) -> CellDensity {
    // The interpolation and the bounds work on blocks.
    let height = if volume.step_y == 1 {
        height_to_sample(volume, final_density, sign_only_above_y)
    } else {
        volume.size_y
    };
    let lower = Volume {
        size_y: height,
        ..*volume
    };
    let add = beard.map(|beard| move |x, y, z| beard.sample(x, y, z));
    let add: Option<&dyn Fn(i32, i32, i32) -> f32> = match &add {
        Some(add) => Some(add),
        None => None,
    };
    CellDensity::sample(final_density, &lower, sign_only_above_y, add)
}

fn find_column_max_y(
    volume: &Volume,
    x: usize,
    z: usize,
    density: &CellDensity,
    aquifer: &mut Aquifer,
) -> i32 {
    let (bx, bz) = (volume.block_x(x), volume.block_z(z));
    for (y, found) in density.column(x, z, volume.size_y).rev() {
        let Density::Value(d) = found else {
            return java::count(y);
        };
        if !aquifer
            .compute_substance(bx, volume.block_y(y), bz, f64::from(d))
            .is_plain_air()
        {
            return java::count(y);
        }
    }
    -1
}
