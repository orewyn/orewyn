//! Spreading light: the rules of vanilla's `propagateIncrease`, run level by level.
//!
//! A cell passes `level - max(1, dampening)` on to each neighbour, unless the facing shapes of
//! the two states close the gap. Vanilla runs a queue in the order that light arrives; the
//! result is the fixed point of these rules, so running the highest level first gives the same
//! levels.
//!
//! Almost every block is either plain (cost 1, no face shapes) or lets no light in. Plain cells
//! spread 64 at a time: the cells of one level, shifted to their six neighbours and masked,
//! are the cells of the next. Only the other cells go through a list, one at a time.

use crate::grid::{Grid, WIDTH};

/// The levels of all cells, as four bit planes: bit `b` of the level of cell `x` of row `r` is
/// bit `x` of `planes[b][r]`.
pub type Planes = [Vec<u64>; 4];

/// The state of one layer of light while it spreads.
pub struct Spread<'g, 'a> {
    grid: &'g Grid<'a>,
    planes: Planes,
    lit: Vec<u64>,
    /// The cells without face shapes that have the current level.
    front: Vec<u64>,
    /// The cells that the bit rule gave the level below the current one.
    next: Vec<u64>,
    /// The first and last row of `front` that may hold a cell.
    span: (usize, usize),
    /// Cells that arrive at a level one at a time, `row * 64 + x`.
    arrivals: [Vec<u32>; 16],
    /// The cells with face shapes that have the current level.
    shaped: Vec<usize>,
}

const NONE: (usize, usize) = (usize::MAX, 0);

fn widen(span: &mut (usize, usize), row: usize) {
    *span = (span.0.min(row), span.1.max(row));
}

impl<'g, 'a> Spread<'g, 'a> {
    /// No light anywhere.
    #[must_use]
    pub fn new(grid: &'g Grid<'a>) -> Self {
        let rows = grid.rows();
        Self {
            grid,
            planes: std::array::from_fn(|_| vec![0; rows]),
            lit: vec![0; rows],
            front: vec![0; rows],
            next: vec![0; rows],
            span: NONE,
            arrivals: std::array::from_fn(|_| Vec::new()),
            shaped: Vec::new(),
        }
    }

    /// Makes `cell` a source of `level`.
    pub fn source(&mut self, cell: u32, level: u8) {
        self.arrivals[usize::from(level.min(15))].push(cell);
    }

    /// Gives every cell of the masks a level of 15.
    pub fn flood(&mut self, open: &[u64]) {
        for (row, &mask) in open.iter().enumerate() {
            let shaped = mask & self.grid.shaped[row];
            let plain = mask & !shaped;
            if plain != 0 {
                self.front[row] = plain;
                self.lit[row] = plain;
                for plane in &mut self.planes {
                    plane[row] = plain;
                }
                widen(&mut self.span, row);
            }
            let mut rest = shaped;
            while rest != 0 {
                if let Ok(cell) = u32::try_from(row * 64 + rest.trailing_zeros() as usize) {
                    self.source(cell, 15);
                }
                rest &= rest - 1;
            }
        }
    }

    /// Spreads the light of the sources as far as it reaches.
    #[must_use]
    pub fn run(mut self) -> Planes {
        for level in (1..=15u8).rev() {
            self.arrive(level);
            let mut next_span = NONE;
            if level >= 2 {
                self.spread_plain(level, &mut next_span);
                for cell in std::mem::take(&mut self.shaped) {
                    self.spread_shaped(level, cell);
                }
            }
            self.shaped.clear();
            if self.span != NONE {
                self.front[self.span.0..=self.span.1].fill(0);
            }
            std::mem::swap(&mut self.front, &mut self.next);
            self.span = next_span;
        }
        self.planes
    }

    fn mark(&mut self, row: usize, mask: u64, level: u8) {
        self.lit[row] |= mask;
        for (b, plane) in self.planes.iter_mut().enumerate() {
            if level >> b & 1 == 1 {
                plane[row] |= mask;
            }
        }
    }

    /// Takes in the cells that arrive at `level` one at a time.
    fn arrive(&mut self, level: u8) {
        for cell in std::mem::take(&mut self.arrivals[usize::from(level)]) {
            let cell = cell as usize;
            let (row, bit) = (cell / 64, 1u64 << (cell % 64));
            if self.lit[row] & bit != 0 {
                continue;
            }
            self.mark(row, bit, level);
            if self.grid.shaped[row] & bit == 0 {
                self.front[row] |= bit;
                widen(&mut self.span, row);
            } else {
                self.shaped.push(cell);
            }
        }
    }

    /// Passes the level of the cells in `front` on to their neighbours.
    fn spread_plain(&mut self, level: u8, next_span: &mut (usize, usize)) {
        if self.span == NONE {
            return;
        }
        // The first and last layer of rows are wall.
        let first = self.span.0.saturating_sub(WIDTH).max(WIDTH);
        let last = (self.span.1 + WIDTH).min(self.grid.rows() - WIDTH - 1);
        for row in first..=last {
            let near = self.front[row] << 1
                | self.front[row] >> 1
                | self.front[row - 1]
                | self.front[row + 1]
                | self.front[row - WIDTH]
                | self.front[row + WIDTH];
            let reached = near & !self.lit[row];
            if reached == 0 {
                continue;
            }
            let plain = reached & self.grid.plain[row];
            if plain != 0 {
                self.next[row] = plain;
                self.mark(row, plain, level - 1);
                widen(next_span, row);
            }
            let mut odd = reached & self.grid.odd[row];
            while odd != 0 {
                self.enter_odd(level, row, odd.trailing_zeros() as usize);
                odd &= odd - 1;
            }
        }
    }

    /// Light from plain neighbours into a cell that needs its own rule.
    fn enter_odd(&mut self, level: u8, row: usize, x: usize) {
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
    fn spread_shaped(&mut self, level: u8, cell: usize) {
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
