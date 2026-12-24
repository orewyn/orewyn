//! `NoiseColumn`: what the noise says about one column, from the bottom up.

use super::Block;
use crate::vanilla::worldgen::math::java;

/// What the noise made of one block of a column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    /// Solid: the material rules decide the block (vanilla's `SOLID`, `null`).
    Solid,
    /// A block that the aquifer chose: air or a fluid.
    Block(Block),
}

impl Cell {
    /// Whether this is air.
    #[must_use]
    pub fn is_air(&self) -> bool {
        matches!(self, Self::Block(b) if b.is_air())
    }

    /// Whether this is the plain air block, which is what vanilla's `== AIR` tests.
    #[must_use]
    pub fn is_plain_air(&self) -> bool {
        matches!(self, Self::Block(b) if b.as_str() == "minecraft:air")
    }
}

/// One column of noise results.
#[derive(Clone, Debug)]
pub struct NoiseColumn {
    /// The block Y of index 0.
    pub min_block_y: i32,
    /// One cell for each block, from the bottom.
    pub cells: Vec<Cell>,
    /// Which cells need a fluid update.
    pub fluid_updates: Vec<bool>,
    /// The index of the highest non-air cell, or -1.
    pub top_index_y: i32,
    /// Difference of the top index of the next and the previous column along X.
    pub surface_gradient_x: i32,
    /// The same along Z.
    pub surface_gradient_z: i32,
}

/// `DimensionType.WAY_BELOW_MIN_Y`: `MIN_Y << 4`, with `MIN_Y` of -2032.
pub const WAY_BELOW_MIN_Y: i32 = -2032 << 4;

impl NoiseColumn {
    /// An all-air column.
    #[must_use]
    pub fn new(min_block_y: i32, size_y: usize) -> Self {
        Self {
            min_block_y,
            cells: vec![Cell::Block(Block::air()); size_y],
            fluid_updates: vec![false; size_y],
            top_index_y: -1,
            surface_gradient_x: 0,
            surface_gradient_z: 0,
        }
    }

    /// Makes the column all air again, so that one serves a whole chunk.
    pub fn reset(&mut self) {
        self.cells.fill(Cell::Block(Block::air()));
        self.fluid_updates.fill(false);
        self.top_index_y = -1;
        self.surface_gradient_x = 0;
        self.surface_gradient_z = 0;
    }

    /// The block Y of the cell at `index_y`.
    #[must_use]
    pub fn block_y(&self, index_y: usize) -> i32 {
        self.min_block_y + java::count(index_y)
    }

    /// `getCeilingBelowIndex`: the index just above the nearest non-solid cell below `index_y`.
    #[must_use]
    pub fn ceiling_below_index(&self, index_y: usize) -> i32 {
        for probe in (0..index_y).rev() {
            if self.cells[probe] != Cell::Solid {
                return java::count(probe) + 1;
            }
        }
        WAY_BELOW_MIN_Y
    }

    /// The block Y of the top cell that is not air.
    #[must_use]
    pub fn top_block_y(&self) -> i32 {
        self.min_block_y + self.top_index_y
    }
}
