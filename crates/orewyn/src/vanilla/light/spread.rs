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
//!
//! A cell that is too far from the middle chunk for its level to arrive there stays dark
//! ([`crate::vanilla::light::reach`]). Light spreads in a band of `y` that its caller chooses so that no light can leave it. The
//! arrays are a thread's own ([`crate::vanilla::light::scratch`]) and only the rows of the band are used.

use std::ops::{Range, RangeInclusive};

use crate::vanilla::light::grid::{Grid, WIDTH};
use crate::vanilla::light::reach::{useful, useful_rows};
use crate::vanilla::light::scratch;

mod cells;

/// The levels of all cells, as four bit planes: bit `b` of the level of cell `x` of row `r` is
/// bit `x` of `planes[b][r]`.
pub type Planes = [Vec<u64>; 4];

/// The levels that one layer of light has after spreading.
pub struct Lit {
    /// The levels of the rows of `ys`; every other row is zero.
    pub planes: Planes,
    /// The band of `y` that the light spread in.
    pub ys: RangeInclusive<usize>,
}

fn rows_of(ys: &RangeInclusive<usize>) -> Range<usize> {
    ys.start() * WIDTH..(ys.end() + 1) * WIDTH
}

impl Drop for Lit {
    fn drop(&mut self) {
        for plane in &mut self.planes {
            scratch::give(std::mem::take(plane), rows_of(&self.ys));
        }
    }
}

/// The state of one layer of light while it spreads.
pub struct Spread<'g, 'a> {
    grid: &'g Grid<'a>,
    /// The band that light spreads in.
    ys: RangeInclusive<usize>,
    planes: Planes,
    lit: Vec<u64>,
    /// The cells without face shapes that have the current level.
    front: Vec<u64>,
    /// The cells that the bit rule gave the level below the current one.
    next: Vec<u64>,
    /// The rows of `front` that hold a cell: bit `z` of the word of `y`.
    active: Vec<u64>,
    /// The same for `next`.
    next_active: Vec<u64>,
    /// Cells that arrive at a level one at a time, `row * 64 + x`.
    arrivals: [Vec<u32>; 16],
    /// The cells with face shapes that have the current level.
    shaped: Vec<usize>,
}

/// Notes that the row holds a cell.
fn activate(active: &mut [u64], row: usize) {
    active[row / WIDTH] |= 1 << (row % WIDTH);
}

impl<'g, 'a> Spread<'g, 'a> {
    /// No light anywhere. Light spreads in the rows of `ys`, which the grid must hold, with
    /// their masks written.
    #[must_use]
    pub fn new(grid: &'g Grid<'a>, ys: RangeInclusive<usize>) -> Self {
        let rows = grid.rows();
        let ys = (*ys.start()).max(1)..=(*ys.end()).min(grid.top());
        Self {
            grid,
            ys,
            planes: std::array::from_fn(|_| scratch::take(rows)),
            lit: scratch::take(rows),
            front: scratch::take(rows),
            next: scratch::take(rows),
            active: vec![0; grid.top() + 2],
            next_active: vec![0; grid.top() + 2],
            arrivals: std::array::from_fn(|_| Vec::new()),
            shaped: Vec::new(),
        }
    }

    /// Makes `cell` a source of `level`.
    pub fn source(&mut self, cell: u32, level: u8) {
        self.arrivals[usize::from(level.min(15))].push(cell);
    }

    /// Gives every cell of the masks a level of 15. From `full` upwards every cell is one of
    /// them, so that only the row of `full` has a neighbour to pass light to.
    pub fn flood(&mut self, open: &[u64], full: usize) {
        for row in rows_of(&self.ys) {
            let mask = open[row];
            let shaped = mask & self.grid.shaped[row];
            let plain = mask & !shaped;
            if plain != 0 {
                self.lit[row] = plain;
                for plane in &mut self.planes {
                    plane[row] = plain;
                }
                let front = plain & useful(15, row % WIDTH);
                if row < (full + 1) * WIDTH && front != 0 {
                    self.front[row] = front;
                    activate(&mut self.active, row);
                }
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
    pub fn run(mut self) -> Lit {
        for level in (1..=15u8).rev() {
            self.arrive(level);
            if level >= 2 {
                self.spread_plain(level);
                for cell in std::mem::take(&mut self.shaped) {
                    self.spread_shaped(level, cell);
                }
            }
            self.shaped.clear();
            self.clear_front();
            std::mem::swap(&mut self.front, &mut self.next);
            std::mem::swap(&mut self.active, &mut self.next_active);
        }
        let rows = rows_of(&self.ys);
        for words in [&mut self.lit, &mut self.front, &mut self.next] {
            scratch::give(std::mem::take(words), rows.clone());
        }
        Lit {
            planes: std::mem::take(&mut self.planes),
            ys: self.ys.clone(),
        }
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
            let matters = useful(level, row % WIDTH) & bit != 0;
            if self.lit[row] & bit != 0 || !matters || !self.ys.contains(&(row / WIDTH)) {
                continue;
            }
            self.mark(row, bit, level);
            if self.grid.shaped[row] & bit == 0 {
                self.front[row] |= bit;
                activate(&mut self.active, row);
            } else {
                self.shaped.push(cell);
            }
        }
    }

    /// Empties `front`, row by row of those that hold a cell.
    fn clear_front(&mut self) {
        for y in self.ys.clone() {
            let mut rows = std::mem::take(&mut self.active[y]);
            while rows != 0 {
                self.front[y * WIDTH + rows.trailing_zeros() as usize] = 0;
                rows &= rows - 1;
            }
        }
    }

    /// Passes the level of the cells in `front` on to their neighbours.
    fn spread_plain(&mut self, level: u8) {
        for y in self.ys.clone() {
            // The rows that are next to a row with a cell, or are one.
            let here = self.active[y];
            let around = here | here << 1 | here >> 1 | self.active[y - 1] | self.active[y + 1];
            let mut rows = around & useful_rows(level - 1);
            while rows != 0 {
                self.spread_into(level, y, rows.trailing_zeros() as usize);
                rows &= rows - 1;
            }
        }
    }

    /// Passes the level of the cells in `front` on to the cells of one row.
    fn spread_into(&mut self, level: u8, y: usize, z: usize) {
        let row = y * WIDTH + z;
        let near = self.front[row] << 1
            | self.front[row] >> 1
            | self.front[row - 1]
            | self.front[row + 1]
            | self.front[row - WIDTH]
            | self.front[row + WIDTH];
        let reached = near & !self.lit[row] & useful(level - 1, z);
        if reached == 0 {
            return;
        }
        let plain = reached & self.grid.plain[row];
        if plain != 0 {
            self.next[row] = plain;
            self.mark(row, plain, level - 1);
            activate(&mut self.next_active, row);
        }
        let mut odd = reached & self.grid.odd[row];
        while odd != 0 {
            self.enter_odd(level, row, odd.trailing_zeros() as usize);
            odd &= odd - 1;
        }
    }
}
