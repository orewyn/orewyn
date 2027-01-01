//! One layer of light: the queues that take light away and spread it again.

use std::collections::VecDeque;

use super::area::{Area, Cell};

/// The work of one layer.
pub struct Flow {
    pub sky: bool,
    /// Cells that lost light, with the level that they had.
    decrease: VecDeque<(Cell, u8)>,
    /// Cells that pass their light on once everything is taken away.
    relight: Vec<Cell>,
    /// Blocks that give light and get it back once everything is taken away.
    emitters: Vec<(Cell, u8)>,
    /// Cells that pass their light on, by their level. The brightest go first, so that a cell
    /// gets its last level the first time.
    increase: [Vec<Cell>; 16],
}

impl Flow {
    pub fn new(sky: bool) -> Self {
        Self {
            sky,
            decrease: VecDeque::new(),
            relight: Vec::new(),
            emitters: Vec::new(),
            increase: std::array::from_fn(|_| Vec::new()),
        }
    }

    /// Empties a cell and everything that may have its light from it. A dark cell counts as
    /// level 1, so that the light around it comes in.
    pub fn take_away(&mut self, area: &mut Area<'_>, cell: Cell) {
        let old = area.light(self.sky, cell).unwrap_or(0);
        if old > 0 {
            area.set_light(self.sky, cell, 0);
        }
        self.decrease.push_back((cell, old.max(1)));
    }

    /// Takes away what came from a cell that stays a sky source, and lets it shine again: the
    /// shape of its block may have changed.
    pub fn renew_source(&mut self, cell: Cell) {
        self.decrease.push_back((cell, 15));
        self.relight.push(cell);
    }

    /// Makes a cell a sky source.
    pub fn add_source(&mut self, area: &mut Area<'_>, cell: Cell) {
        area.set_light(self.sky, cell, 15);
        self.relight.push(cell);
    }

    /// Notes the light that the block in a cell gives.
    pub fn emit(&mut self, area: &mut Area<'_>, cell: Cell) {
        let level = area.emission(cell);
        if level > 0 {
            self.emitters.push((cell, level));
        }
    }

    pub fn run(mut self, area: &mut Area<'_>) {
        while let Some((cell, old)) = self.decrease.pop_front() {
            self.darken(area, cell, old);
        }
        for (cell, level) in std::mem::take(&mut self.emitters) {
            if area.light(self.sky, cell).is_some_and(|now| now < level) {
                area.set_light(self.sky, cell, level);
            }
            self.relight.push(cell);
        }
        // A cell beside several that went dark is noted once for each of them.
        self.relight.sort_unstable();
        self.relight.dedup();
        for cell in std::mem::take(&mut self.relight) {
            let level = area.light(self.sky, cell).unwrap_or(0);
            self.increase[usize::from(level & 15)].push(cell);
        }
        for level in (2..=15u8).rev() {
            for cell in std::mem::take(&mut self.increase[usize::from(level)]) {
                self.brighten(area, cell, level);
            }
        }
    }

    /// A neighbour that is darker than the cell was may have its light from it and loses it;
    /// any other one lights the hole again.
    fn darken(&mut self, area: &mut Area<'_>, cell: Cell, old: u8) {
        for dir in 0..6 {
            let Some(near) = area.near(cell, dir) else {
                continue;
            };
            let Some(level) = area.light(self.sky, near).filter(|l| *l > 0) else {
                continue;
            };
            if level < old {
                area.set_light(self.sky, near, 0);
                self.decrease.push_back((near, level));
                if !self.sky {
                    self.emit(area, near);
                }
            } else {
                self.relight.push(near);
            }
        }
    }

    /// Passes `level - max(1, dampening)` to each neighbour that the face shapes let it into.
    fn brighten(&mut self, area: &mut Area<'_>, cell: Cell, level: u8) {
        if area.light(self.sky, cell) != Some(level) {
            return;
        }
        let from = area.state(cell);
        for dir in 0..6 {
            let Some(near) = area.near(cell, dir) else {
                continue;
            };
            let Some(now) = area.light(self.sky, near).filter(|l| *l < level - 1) else {
                continue;
            };
            let to = area.state(near);
            let new = level.saturating_sub(to.cost());
            if new > now && !from.occludes(to, dir) {
                area.set_light(self.sky, near, new);
                self.increase[usize::from(new & 15)].push(near);
            }
        }
    }
}
