//! The work area: the chunk and its eight neighbours as bit masks, one bit for each block.
//!
//! The grid is 3 by 3 chunks wide, with a ring of wall around it that keeps the spreading code
//! free of bounds checks. A row holds the blocks of one `y` and `z` in one `u64`, bit `x`. The grid
//! reaches from one chunk section below the dimension to one chunk section above the highest block
//! that is not air: everything higher is open sky without block light.
//!
//! The masks of a layer of chunk sections are written when light first needs them
//! ([`Grid::ensure`]). Most layers are never needed: sky light stops a few blocks below the
//! lowest column that sees the sky, and block light stays near the blocks that give it.

use std::ops::RangeInclusive;

use orewyn_shared::world::Chunk;
use orewyn_shared::world::provider::NeighbourRef;

use crate::vanilla::light::props::{LightProps, StateLight};
use crate::vanilla::light::scratch;

mod air;
mod fill;
mod rows;

use air::only_air;

/// Width of the grid in blocks and rows: three chunks and a wall on each side.
pub const WIDTH: usize = 50;

/// The bits of a class in [`LightProps::flags`], which are also the lane of its mask.
pub mod flag {
    /// Light enters for a cost of 1 and no face shape counts.
    pub const PLAIN: u8 = 1;
    /// Light can enter, but not by the plain rule.
    pub const ODD: u8 = 2;
    /// A face shape counts.
    pub const SHAPED: u8 = 4;
    /// No dampening: sky light passes straight down.
    pub const CLEAR: u8 = 8;
}

/// A block that gives light.
#[derive(Debug, Clone, Copy)]
pub struct Emitter {
    /// The cell, `row * 64 + x`.
    pub cell: u32,
    /// The level it gives, 1 to 15.
    pub level: u8,
}

/// The light-relevant properties of all blocks around a chunk, as masks by row.
pub struct Grid<'a> {
    /// The properties of the block states.
    pub props: &'a LightProps,
    chunks: [Option<&'a Chunk>; 9],
    /// Number of chunk sections of the dimension.
    pub sections: usize,
    /// Chunk sections in the grid, the one below the dimension included.
    pub layers: usize,
    /// One mask for each row `y * WIDTH + z` of the cells with [`flag::PLAIN`]. Like the next
    /// three, it is zero in a layer that [`Grid::ensure`] has not written.
    pub plain: Vec<u64>,
    /// The cells with [`flag::ODD`].
    pub odd: Vec<u64>,
    /// The cells with [`flag::SHAPED`].
    pub shaped: Vec<u64>,
    /// The cells with [`flag::CLEAR`].
    pub clear: Vec<u64>,
    /// The cells of chunk sections that hold only air, one mask for each `layer * WIDTH + z`,
    /// in the layers that are written.
    pub only_air: Vec<u64>,
    /// The mask of the columns that are part of the grid, one for each `z`.
    pub present: [u64; WIDTH],
    /// The layers whose masks are written.
    filled: Vec<bool>,
    /// The [`flag`] bits of the masks that hold a bit: the other masks are all zero.
    written: u8,
}

/// The offset in bits and rows of the chunk in slot `(dx + 1) + (dz + 1) * 3`.
fn origin(slot: usize) -> (usize, usize) {
    ((slot % 3) * 16 + 1, (slot / 3) * 16 + 1)
}

impl<'a> Grid<'a> {
    /// Builds the grid. Neighbours that are missing stay wall.
    ///
    /// # Errors
    ///
    /// Fails if a neighbour has another height than the chunk, or an offset beyond one chunk.
    pub fn build(
        props: &'a LightProps,
        chunk: &'a Chunk,
        neighbours: &[NeighbourRef<'a>],
    ) -> Result<Self, String> {
        let mut chunks = [None; 9];
        chunks[4] = Some(chunk);
        for n in neighbours {
            let (dx, dz) = (i32::from(n.dx), i32::from(n.dz));
            if dx.abs() > 1 || dz.abs() > 1 || (dx == 0 && dz == 0) {
                return Err(format!(
                    "neighbour offset {dx}, {dz} is not around the chunk"
                ));
            }
            if n.chunk.dimension != chunk.dimension {
                return Err("a neighbour has another height than the chunk".to_owned());
            }
            let slot = usize::try_from((dx + 1) + (dz + 1) * 3).unwrap_or(4);
            chunks[slot] = Some(n.chunk);
        }
        let sections = chunk.dimension.sections();
        let highest = chunks
            .iter()
            .flatten()
            .map(|c| {
                c.sections
                    .iter()
                    .rposition(|s| !only_air(props, s))
                    .map_or(0, |s| s + 1)
            })
            .max()
            .unwrap_or(0);
        let layers = (highest + 2).min(sections + 2);
        let rows = (layers * 16 + 2) * WIDTH;
        let mut grid = Self {
            props,
            chunks,
            sections,
            layers,
            plain: scratch::take(rows),
            odd: scratch::take(rows),
            shaped: scratch::take(rows),
            clear: scratch::take(rows),
            only_air: vec![0; layers * WIDTH],
            present: [0; WIDTH],
            filled: vec![false; layers],
            written: 0,
        };
        for slot in 0..9 {
            grid.place_chunk(slot);
        }
        Ok(grid)
    }

    /// Writes the masks of the layers that hold the rows of `ys`, where they are not written.
    pub fn ensure(&mut self, ys: RangeInclusive<usize>) {
        let layer = |y: usize| y.saturating_sub(1) / 16;
        for layer in layer(*ys.start())..=layer(*ys.end()).min(self.layers.saturating_sub(1)) {
            if !std::mem::replace(&mut self.filled[layer], true) {
                for slot in 0..9 {
                    self.fill_layer(slot, layer);
                }
            }
        }
    }

    /// Whether a block of the masks that are written has a face shape.
    #[must_use]
    pub fn has_shapes(&self) -> bool {
        self.written & flag::SHAPED != 0
    }

    /// The highest `y` of the grid that is not wall.
    #[must_use]
    pub fn top(&self) -> usize {
        self.layers * 16
    }

    /// The number of rows, the wall below and above included.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.plain.len()
    }

    /// The properties of the block at `cell` (`row * 64 + x`), which must not be wall.
    #[must_use]
    pub fn state_at(&self, cell: usize) -> &'a StateLight {
        let (row, x) = (cell / 64, cell % 64);
        let (y, z) = (row / WIDTH - 1, row % WIDTH - 1);
        let x = x - 1;
        let section = self.chunks[z / 16 * 3 + x / 16]
            .zip((y / 16).checked_sub(1))
            .and_then(|(c, s)| c.sections.get(s));
        let class = section.map_or_else(
            || self.props.air(),
            |s| self.props.class(s.block(x % 16, y % 16, z % 16)),
        );
        self.props.get(class)
    }
}

impl Drop for Grid<'_> {
    fn drop(&mut self) {
        let layers = self.filled.iter().enumerate().filter(|(_, f)| **f);
        let rows: Vec<_> = layers
            .map(|(layer, _)| (layer * 16 + 1) * WIDTH..(layer * 16 + 17) * WIDTH)
            .collect();
        for (n, mask) in [
            &mut self.plain,
            &mut self.odd,
            &mut self.shaped,
            &mut self.clear,
        ]
        .into_iter()
        .enumerate()
        {
            if self.written >> n & 1 == 1 {
                for rows in &rows {
                    mask[rows.clone()].fill(0);
                }
            }
            scratch::give(std::mem::take(mask), 0..0);
        }
    }
}
