//! The work area: the chunk and its eight neighbours as one grid of light classes.
//!
//! The grid is 3 by 3 chunks wide and one chunk section taller than the chunk on each side,
//! because vanilla stores light there. A ring of wall around it keeps the spreading code free of
//! bounds checks: light never enters a wall.

use loam_world::provider::NeighbourRef;
use loam_world::{Chunk, PaletteKind};

use crate::light::props::LightProps;

/// Width of the grid in cells: three chunks and a wall on each side.
pub const WIDTH: usize = 50;

/// The classes of all blocks around a chunk.
pub struct Grid {
    /// One class per cell, `(y * WIDTH + z) * WIDTH + x`.
    pub classes: Vec<u16>,
    /// Number of rows, wall included.
    pub rows: usize,
    /// Number of chunk sections of the chunk, without the two extra.
    pub sections: usize,
    /// Whether each chunk section holds only air, for each present chunk, in the order of
    /// `present`: index `chunk * sections + section`.
    pub only_air: Vec<bool>,
    /// Whether the chunk at offset `(dx + 1) + (dz + 1) * 3` is part of the grid.
    pub present: [bool; 9],
}

impl Grid {
    /// The index of the cell at grid coordinates.
    #[must_use]
    pub fn index(x: usize, y: usize, z: usize) -> usize {
        (y * WIDTH + z) * WIDTH + x
    }

    /// Builds the grid. Neighbours that are missing stay wall.
    ///
    /// # Errors
    ///
    /// Fails if a neighbour has another height than the chunk, or an offset beyond one chunk.
    pub fn build(
        props: &LightProps,
        chunk: &Chunk,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<Self, String> {
        let sections = chunk.dimension.sections();
        let rows = (sections + 2) * 16 + 2;
        let mut grid = Self {
            classes: vec![props.wall(); WIDTH * WIDTH * rows],
            rows,
            sections,
            only_air: vec![true; 9 * sections],
            present: [false; 9],
        };
        grid.fill_chunk(props, chunk, 0, 0);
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
            grid.fill_chunk(props, n.chunk, dx, dz);
        }
        Ok(grid)
    }

    fn fill_chunk(&mut self, props: &LightProps, chunk: &Chunk, dx: i32, dz: i32) {
        let cx = usize::try_from((dx + 1) * 16 + 1).unwrap_or(1);
        let cz = usize::try_from((dz + 1) * 16 + 1).unwrap_or(1);
        let slot = usize::try_from((dx + 1) + (dz + 1) * 3).unwrap_or(4);
        self.present[slot] = true;
        let air = props.air();
        for y in 1..=(self.sections + 2) * 16 {
            for z in 0..16 {
                let start = Self::index(cx, y, cz + z);
                self.classes[start..start + 16].fill(air);
            }
        }
        for (s, section) in chunk.sections.iter().enumerate() {
            let base = (s + 1) * 16 + 1;
            let only_air = &mut self.only_air[slot * self.sections + s];
            if section.blocks.kind() == PaletteKind::Single {
                let class = props.class(section.blocks.get(0));
                *only_air = props.get(class).air;
                if class == air {
                    continue;
                }
                for y in 0..16 {
                    for z in 0..16 {
                        let start = Self::index(cx, base + y, cz + z);
                        self.classes[start..start + 16].fill(class);
                    }
                }
                continue;
            }
            let mut all_air = true;
            for i in 0..4096 {
                let (x, y, z) = (i & 15, i >> 8, (i >> 4) & 15);
                let at = Self::index(cx + x, base + y, cz + z);
                let class = props.class(section.blocks.get(i));
                all_air &= props.get(class).air;
                self.classes[at] = class;
            }
            *only_air = all_air;
        }
    }
}
