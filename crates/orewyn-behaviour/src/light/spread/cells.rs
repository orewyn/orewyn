//! The cells that light enters or leaves one at a time: those with a cost above 1 or a face
//! shape.

use super::Spread;
use crate::vanilla::light::grid::WIDTH;

impl Spread<'_, '_> {
    /// Light from plain neighbours into a cell that needs its own rule.
    pub(super) fn enter_odd(&mut self, level: u8, row: usize, x: usize) {
        let to = self.grid.state_at(row * 64 + x);
        let Some(new) = level.checked_sub(to.cost()).filter(|n| *n > 0) else {
            return;
        };
        // The neighbour that the light comes from, and its direction towards this cell.
        let from = [
            (row + WIDTH, x, 0),
            (row - WIDTH, x, 1),
            (row + 1, x, 2),
            (row - 1, x, 3),
            (row, x + 1, 4),
            (row, x - 1, 5),
        ];
        let air = self.grid.props.get(self.grid.props.air());
        let open = from
            .iter()
            .any(|&(r, x, dir)| self.front[r] >> x & 1 == 1 && !air.occludes(to, dir));
        if let Ok(cell) = u32::try_from(row * 64 + x)
            && open
        {
            self.source(cell, new);
        }
    }

    /// Passes the level of a cell with face shapes on to its neighbours.
    pub(super) fn spread_shaped(&mut self, level: u8, cell: usize) {
        let grid = self.grid;
        let from = grid.state_at(cell);
        let (row, x) = (cell / 64, cell % 64);
        let air = grid.props.get(grid.props.air());
        let near = [
            (row - WIDTH, x),
            (row + WIDTH, x),
            (row - 1, x),
            (row + 1, x),
            (row, x - 1),
            (row, x + 1),
        ];
        for (dir, (row, x)) in near.into_iter().enumerate() {
            let bit = 1u64 << x;
            if (grid.plain[row] | grid.odd[row]) & bit == 0 || self.lit[row] & bit != 0 {
                continue;
            }
            let to = if (grid.odd[row] | grid.shaped[row]) & bit == 0 {
                air
            } else {
                grid.state_at(row * 64 + x)
            };
            let new = level.checked_sub(to.cost()).filter(|n| *n > 0);
            if let Some(new) = new
                && !from.occludes(to, dir)
                && let Ok(cell) = u32::try_from(row * 64 + x)
            {
                self.source(cell, new);
            }
        }
    }
}
