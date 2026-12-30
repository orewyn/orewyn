//! The sides that a fluid flows to, which are those with the shortest way to a hole.

use orewyn_shared::world::behaviour::{Pos, Side};

use super::flow::{Flow, HORIZONTAL_ORDINAL};
use super::{Fluid, shape};
use crate::vanilla::blocks::look::HORIZONTAL;
use crate::vanilla::worldgen::features::State;

/// Longer than any way to a hole.
const FAR: u32 = 1000;
/// How far from the fluid that spreads a cell of the search can be: the side, then the slope
/// distance.
const REACH: i32 = 5;
/// The cells of the square around the spreading fluid.
const WIDTH: usize = 2 * REACH as usize + 1;
/// A set of cells is a bit of each, so a search needs no list on the heap.
const _: () = assert!(WIDTH * WIDTH <= u128::BITS as usize);

/// What one spread already knows of the holes around it: the four sides search the same cells.
pub(super) struct Holes {
    around: Pos,
    known: [Option<bool>; WIDTH * WIDTH],
}

impl Holes {
    fn new(around: Pos) -> Self {
        Self {
            around,
            known: [None; WIDTH * WIDTH],
        }
    }

    /// The cell of a position in the square.
    fn cell(&self, pos: Pos) -> usize {
        let at = |axis: usize| usize::try_from(pos[axis] - self.around[axis] + REACH).unwrap_or(0);
        (at(0) * WIDTH + at(2)).min(WIDTH * WIDTH - 1)
    }

    /// The position of a cell, at the height of `around`.
    fn pos(&self, cell: u32) -> Pos {
        let offset = |v: u32| i32::try_from(v).unwrap_or(0) - REACH;
        let [x, y, z] = self.around;
        let width = 2 * REACH.unsigned_abs() + 1;
        [x + offset(cell / width), y, z + offset(cell % width)]
    }

    fn is_hole(&mut self, flow: &Flow<'_>, pos: Pos) -> bool {
        let cell = self.cell(pos);
        *self.known[cell].get_or_insert_with(|| flow.is_hole(pos))
    }
}

impl Flow<'_> {
    /// The sides to flow to from `pos`, with the fluid that each gets, in the order of
    /// vanilla's enum map.
    pub(super) fn spread_sides(&self, pos: Pos, state: State) -> Vec<(Side, Fluid)> {
        let mut holes = Holes::new(pos);
        let mut best = FAR;
        let mut sides = Vec::new();
        for side in HORIZONTAL {
            let next = side.from(pos);
            let there = self.get(next);
            if !self.may_pass(state, side, there) {
                continue;
            }
            let Some(fluid) = self.new_fluid(next, there) else {
                continue;
            };
            if !shape::holds(&self.w, there, fluid) {
                continue;
            }
            let distance = if holes.is_hole(self, next) {
                0
            } else {
                self.slope(&mut holes, next, side.opposite())
            };
            if distance < best {
                sides.clear();
            }
            if distance <= best {
                if self.replaceable(there, fluid, side) {
                    sides.push((side, fluid));
                }
                best = distance;
            }
        }
        sides.sort_by_key(|(side, _)| HORIZONTAL_ORDINAL.iter().position(|s| s == side));
        sides
    }

    /// How many blocks from `start` to the nearest hole, the first of them not going `back`.
    /// Vanilla walks every path; the shortest one is the same when the cells are searched ring by
    /// ring.
    fn slope(&self, holes: &mut Holes, start: Pos, back: Side) -> u32 {
        let mut seen = 1u128 << holes.cell(start);
        let mut ring = seen;
        for depth in 1..=self.rules.slope {
            let mut next_ring = 0;
            let mut left = ring;
            while left != 0 {
                let pos = holes.pos(left.trailing_zeros());
                left &= left - 1;
                let skip = (pos == start).then_some(back);
                if self.walk(holes, &mut seen, pos, skip, &mut next_ring) {
                    return depth;
                }
            }
            ring = next_ring;
        }
        FAR
    }

    /// Steps from `pos` to each cell not yet `seen` that the fluid can flow to, but not to the
    /// side of `skip`, and adds it to `next_ring`. True at the first hole.
    fn walk(
        &self,
        holes: &mut Holes,
        seen: &mut u128,
        pos: Pos,
        skip: Option<Side>,
        next_ring: &mut u128,
    ) -> bool {
        let flowing = Fluid::flowing(self.kind, 1, false);
        let state = self.get(pos);
        for side in HORIZONTAL {
            let next = side.from(pos);
            let bit = 1u128 << holes.cell(next);
            if *seen & bit != 0 || skip == Some(side) {
                continue;
            }
            let there = self.get(next);
            if !self.may_pass(state, side, there) || !shape::holds(&self.w, there, flowing) {
                continue;
            }
            if holes.is_hole(self, next) {
                return true;
            }
            *seen |= bit;
            *next_ring |= bit;
        }
        false
    }
}
