//! A density function over a chunk, sampled one cell at a time and only where a block asks.
//! The values are those of the volume path over the whole chunk.

use crate::worldgen::density::{Bounds, Sampler};
use crate::worldgen::volume::Volume;

/// Blocks along each axis of a cell: the cells that the overworld's functions upscale.
const CELL: [usize; 3] = [4, 8, 4];

#[derive(Clone)]
enum Cell {
    Unknown,
    /// No value in it is above zero.
    Skipped,
    Values(Vec<f32>),
}

/// The lazily filled cells of one function over one chunk.
pub(super) struct Cells {
    sampler: Sampler,
    volume: Volume,
    filled: Vec<Cell>,
    bounds: Option<Bounds>,
}

impl Cells {
    pub(super) fn new(sampler: Sampler, volume: Volume) -> Self {
        let count = [volume.size_x, volume.size_y, volume.size_z]
            .iter()
            .zip(CELL)
            .map(|(size, cell)| size.div_ceil(cell))
            .product();
        Self {
            sampler,
            volume,
            filled: vec![Cell::Unknown; count],
            bounds: None,
        }
    }

    /// For a reader to which every value of zero or less is the same: cells where the
    /// bounds show that there is nothing else are not computed, and read as zero.
    pub(super) fn skipping_non_positive(mut self) -> Self {
        self.bounds = Some(Bounds::new(self.sampler.clone(), self.volume));
        self
    }

    pub(super) fn get(&mut self, x: i32, y: i32, z: i32) -> f32 {
        let v = self.volume;
        let inside =
            |at: i32, min: i32, size: usize| usize::try_from(at - min).ok().filter(|i| *i < size);
        let (Some(ix), Some(iy), Some(iz)) = (
            inside(x, v.min_x, v.size_x),
            inside(y, v.min_y, v.size_y),
            inside(z, v.min_z, v.size_z),
        ) else {
            return self.sampler.sample_value(x, y, z);
        };
        let [cx, cy, cz] = CELL;
        let (rows, along_z) = (v.size_y.div_ceil(cy), v.size_z.div_ceil(cz));
        let index = iy / cy + (iz / cz + ix / cx * along_z) * rows;
        let cell = self.cell_volume(ix - ix % cx, iy - iy % cy, iz - iz % cz);
        if matches!(self.filled[index], Cell::Unknown) {
            self.filled[index] = self.fill(&cell);
        }
        match &self.filled[index] {
            Cell::Values(values) => values[cell.index(ix % cx, iy % cy, iz % cz)],
            Cell::Unknown | Cell::Skipped => 0.0,
        }
    }

    fn cell_volume(&self, ix: usize, iy: usize, iz: usize) -> Volume {
        let v = self.volume;
        let [cx, cy, cz] = CELL;
        Volume::new(
            [
                cx.min(v.size_x - ix),
                cy.min(v.size_y - iy),
                cz.min(v.size_z - iz),
            ],
            [v.block_x(ix), v.block_y(iy), v.block_z(iz)],
        )
    }

    fn fill(&mut self, cell: &Volume) -> Cell {
        if self.bounds.as_mut().is_some_and(|b| b.upper(cell) <= 0.0) {
            return Cell::Skipped;
        }
        let mut values = vec![0.0; cell.size()];
        self.sampler.sample_volume(&mut values, cell);
        Cell::Values(values)
    }
}
