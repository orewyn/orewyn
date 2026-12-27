//! One layer of light: the queues that take light away and spread it again.

use std::collections::VecDeque;

use orewyn_shared::world::behaviour::Pos;

use super::area::Area;

/// The neighbours of a cell, in the order of the directions of the light report.
const STEPS: [Pos; 6] = [
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
    [-1, 0, 0],
    [1, 0, 0],
];

fn step([x, y, z]: Pos, [dx, dy, dz]: Pos) -> Pos {
    [
        x.saturating_add(dx),
        y.saturating_add(dy),
        z.saturating_add(dz),
    ]
}

/// The work of one layer.
pub struct Flow {
    pub sky: bool,
    /// Cells that lost light, with the level that they had.
    decrease: VecDeque<(Pos, u8)>,
    /// Cells that pass their light on.
    increase: VecDeque<Pos>,
    /// Blocks that give light and get it back once everything is taken away.
    emitters: Vec<(Pos, u8)>,
}

impl Flow {
    pub fn new(sky: bool) -> Self {
        Self {
            sky,
            decrease: VecDeque::new(),
            increase: VecDeque::new(),
            emitters: Vec::new(),
        }
    }

    /// Empties a cell and everything that may have its light from it. A dark cell counts as
    /// level 1, so that the light around it comes in.
    pub fn take_away(&mut self, area: &mut Area<'_>, pos: Pos) {
        let old = area.light(self.sky, pos).unwrap_or(0);
        area.set_light(self.sky, pos, 0);
        self.decrease.push_back((pos, old.max(1)));
    }

    /// Takes away what came from a cell that stays a sky source, and lets it shine again: the
    /// shape of its block may have changed.
    pub fn renew_source(&mut self, pos: Pos) {
        self.decrease.push_back((pos, 15));
        self.increase.push_back(pos);
    }

    /// Makes a cell a sky source.
    pub fn add_source(&mut self, area: &mut Area<'_>, pos: Pos) {
        area.set_light(self.sky, pos, 15);
        self.increase.push_back(pos);
    }

    /// Notes the light that the block at a cell gives.
    pub fn emit(&mut self, area: &Area<'_>, pos: Pos) {
        let level = area.state(pos).emission;
        if level > 0 {
            self.emitters.push((pos, level));
        }
    }

    pub fn run(mut self, area: &mut Area<'_>) {
        while let Some((pos, old)) = self.decrease.pop_front() {
            self.darken(area, pos, old);
        }
        for (pos, level) in std::mem::take(&mut self.emitters) {
            if area.light(self.sky, pos).is_some_and(|now| now < level) {
                area.set_light(self.sky, pos, level);
            }
            self.increase.push_back(pos);
        }
        while let Some(pos) = self.increase.pop_front() {
            self.brighten(area, pos);
        }
    }

    /// A neighbour that is darker than the cell was may have its light from it and loses it;
    /// any other one lights the hole again.
    fn darken(&mut self, area: &mut Area<'_>, pos: Pos, old: u8) {
        for by in STEPS {
            let near = step(pos, by);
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
                self.increase.push_back(near);
            }
        }
    }

    /// Passes `level - max(1, dampening)` to each neighbour that the face shapes let it into.
    fn brighten(&mut self, area: &mut Area<'_>, pos: Pos) {
        let Some(level) = area.light(self.sky, pos).filter(|l| *l > 1) else {
            return;
        };
        let from = area.state(pos);
        for (dir, by) in STEPS.into_iter().enumerate() {
            let near = step(pos, by);
            let Some(now) = area.light(self.sky, near).filter(|l| *l < level - 1) else {
                continue;
            };
            let to = area.state(near);
            let new = level.saturating_sub(to.cost());
            if new > now && !from.occludes(to, dir) {
                area.set_light(self.sky, near, new);
                self.increase.push_back(near);
            }
        }
    }
}
