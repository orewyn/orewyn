//! `NoiseChunk`: the density of a chunk's volume, through the aquifer, as columns.

use super::aquifer::Aquifer;
use super::column::{Cell, NoiseColumn};
use crate::density::Sampler;
use crate::structure::Beardifier;
use crate::volume::Volume;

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
        let mut density = vec![0.0; volume.size()];
        final_density.sample_volume(&mut density, &volume);
        if let Some(beard) = beard {
            for x in 0..volume.size_x {
                for z in 0..volume.size_z {
                    for y in 0..volume.size_y {
                        density[volume.index(x, y, z)] +=
                            beard.sample(volume.block_x(x), volume.block_y(y), volume.block_z(z));
                    }
                }
            }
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
