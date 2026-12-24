//! The density of a volume, kept by cell: a cell whose sign is known holds no values, so
//! only mixed cells are interpolated and no buffer of the whole volume exists.

use super::cell_eval::CellEval;
use super::sampler::Sampler;
use crate::vanilla::worldgen::volume::Volume;

/// What is known about one block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Density {
    /// Above zero; by how much is not kept.
    Solid,
    /// The value, or -1 where only its sign matters and it is not above zero.
    Value(f32),
}

#[derive(Clone, Copy)]
enum Cell {
    Solid,
    Gap,
    /// Where its values start in [`CellDensity::values`].
    Values(usize),
}

/// A function over the lower part of a volume, cell by cell. Above that part it is -1.
pub struct CellDensity {
    /// Points of a cell along X, Y and Z.
    size: [usize; 3],
    /// Points of the sampled volume along X, Y and Z.
    points: [usize; 3],
    cells: Vec<Cell>,
    values: Vec<f32>,
}

impl CellDensity {
    /// `sampler` over `volume`. A block of a cell that starts above `sign_only_above_y`
    /// may be -1 instead of a value that is not above zero, and a value above zero may be
    /// [`Density::Solid`]. With `add`, which is added to each value, every value is kept.
    #[must_use]
    pub fn sample(
        sampler: &Sampler,
        volume: &Volume,
        sign_only_above_y: i32,
        add: Option<&dyn Fn(i32, i32, i32) -> f32>,
    ) -> Self {
        let size = super::cell_volume::cell_size(&sampler.graph, sampler.root);
        let points = [volume.size_x, volume.size_y, volume.size_z];
        let count: [usize; 3] = std::array::from_fn(|a| points[a].div_ceil(size[a]));
        let mut me = Self {
            size,
            points,
            cells: Vec::with_capacity(count.iter().product()),
            values: Vec::new(),
        };
        if volume.size_y == 0 {
            return me;
        }
        let mut eval = CellEval::new(&sampler.graph, *volume);
        for x in 0..count[0] {
            for z in 0..count[2] {
                for y in 0..count[1] {
                    let cell = me.cell_volume(volume, [x, y, z]);
                    eval.start(cell);
                    let found = me.decide(&mut eval, sampler.root, &cell, sign_only_above_y, add);
                    me.cells.push(found);
                }
            }
        }
        me
    }

    fn cell_volume(&self, volume: &Volume, at: [usize; 3]) -> Volume {
        let [sx, sy, sz] = self.size;
        let [x, y, z] = [at[0] * sx, at[1] * sy, at[2] * sz];
        Volume {
            size_x: sx.min(volume.size_x - x),
            size_y: sy.min(volume.size_y - y),
            size_z: sz.min(volume.size_z - z),
            min_x: volume.block_x(x),
            min_y: volume.block_y(y),
            min_z: volume.block_z(z),
            ..*volume
        }
    }

    fn decide(
        &mut self,
        eval: &mut CellEval,
        root: usize,
        cell: &Volume,
        sign_only_above_y: i32,
        add: Option<&dyn Fn(i32, i32, i32) -> f32>,
    ) -> Cell {
        if add.is_none() {
            let bounds = eval.bounds(root);
            if bounds.lo > 0.0 {
                return Cell::Solid;
            }
            if bounds.hi <= 0.0 && cell.min_y > sign_only_above_y {
                return Cell::Gap;
            }
        }
        let start = self.values.len();
        self.values.extend_from_slice(eval.values(root));
        if let Some(add) = add {
            let mut i = start;
            for x in 0..cell.size_x {
                for z in 0..cell.size_z {
                    for y in 0..cell.size_y {
                        self.values[i] += add(cell.block_x(x), cell.block_y(y), cell.block_z(z));
                        i += 1;
                    }
                }
            }
        }
        Cell::Values(start)
    }

    /// The density of column `(x, z)` of the volume, from the bottom up: one item for each
    /// block of the volume's height `size_y`, with its index.
    #[must_use]
    pub fn column(
        &self,
        x: usize,
        z: usize,
        size_y: usize,
    ) -> impl DoubleEndedIterator<Item = (usize, Density)> {
        let [_, height, depth] = self.points;
        let [sx, sy, sz] = self.size;
        let first = (x / sx * depth.div_ceil(sz) + z / sz) * height.div_ceil(sy);
        // The cells at the far edges may be smaller.
        let size_z = sz.min(depth - z / sz * sz);
        let in_layer = x % sx * size_z + z % sz;
        (0..size_y.div_ceil(sy)).flat_map(move |cy| {
            let base = cy * sy;
            let rows = sy.min(size_y - base);
            let cell = (base < height).then(|| self.cells[first + cy]);
            let size_y = sy.min(height.saturating_sub(base));
            (0..rows).map(move |y| {
                let density = match cell {
                    Some(Cell::Solid) => Density::Solid,
                    Some(Cell::Values(start)) => {
                        Density::Value(self.values[start + in_layer * size_y + y])
                    }
                    Some(Cell::Gap) | None => Density::Value(-1.0),
                };
                (base + y, density)
            })
        })
    }
}
