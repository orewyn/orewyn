//! The work area: the chunk and its eight neighbours as bit masks, one bit for each block.
//!
//! The grid is 3 by 3 chunks wide, with a ring of wall around it that keeps the spreading code
//! free of bounds checks. A row holds the blocks of one `y` and `z` in one `u64`, bit `x`. The grid
//! reaches from one chunk section below the dimension to one chunk section above the highest block
//! that is not air: everything higher is open sky without block light.

use loam_world::Chunk;
use loam_world::provider::NeighbourRef;

use crate::props::{LightProps, StateLight};

mod fill;
mod rows;

use fill::only_air;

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
    /// One mask for each row `y * WIDTH + z` of the cells with [`flag::PLAIN`].
    pub plain: Vec<u64>,
    /// The cells with [`flag::ODD`].
    pub odd: Vec<u64>,
    /// The cells with [`flag::SHAPED`].
    pub shaped: Vec<u64>,
    /// The cells with [`flag::CLEAR`].
    pub clear: Vec<u64>,
    /// The cells of chunk sections that hold only air, one mask for each `layer * WIDTH + z`.
    pub only_air: Vec<u64>,
    /// The mask of the columns that are part of the grid, one for each `z`.
    pub present: [u64; WIDTH],
    /// The blocks that give light.
    pub emitters: Vec<Emitter>,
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
            plain: vec![0; rows],
            odd: vec![0; rows],
            shaped: vec![0; rows],
            clear: vec![0; rows],
            only_air: vec![0; layers * WIDTH],
            present: [0; WIDTH],
            emitters: Vec::new(),
        };
        for slot in 0..9 {
            grid.fill_chunk(slot);
        }
        Ok(grid)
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
