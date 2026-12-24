//! What the rules read of the ticking block, and the random numbers of its tick.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::{Cause, Change, Reaction, TickRandom};

use super::Trees;
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::{State, can_survive, flag};

/// The block that ticks.
#[derive(Clone, Copy)]
pub(crate) struct Cx<'a> {
    pub w: World<'a>,
    pub trees: &'a Trees,
    pub pos: Pos,
    pub state: State,
}

/// The random numbers of a tick, with the calls that the rules make.
pub(crate) struct Dice<'a>(pub &'a mut TickRandom);

impl Dice<'_> {
    /// `nextInt(bound)`.
    pub fn below(&mut self, bound: u32) -> u32 {
        self.0.next_below(bound)
    }

    /// `nextInt(bound) == 0`.
    pub fn one_in(&mut self, bound: u32) -> bool {
        self.below(bound) == 0
    }

    /// Whether `nextFloat()` is below `chance`.
    pub fn chance(&mut self, chance: f32) -> bool {
        const STEPS: u16 = 10_000;
        let at = u16::try_from(self.below(u32::from(STEPS))).unwrap_or(0);
        f32::from(at) / f32::from(STEPS) < chance
    }

    /// `nextInt(2 * reach + 1) - reach`.
    pub fn around(&mut self, reach: i32) -> i32 {
        let bound = u32::try_from(reach.saturating_mul(2).saturating_add(1)).unwrap_or(1);
        i32::try_from(self.below(bound)).unwrap_or(0) - reach
    }

    /// One of `items`, which must not be empty.
    pub fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        let len = u32::try_from(items.len()).unwrap_or(0);
        items.get(self.below(len) as usize).copied()
    }
}

impl Cx<'_> {
    /// The raw brightness with no darkening: `getRawBrightness(pos, 0)`.
    pub fn brightness(&self, pos: Pos) -> u8 {
        let (sky, block) = self.w.view.light(pos).unwrap_or((0, 0));
        sky.max(block)
    }

    /// `getMaxLocalRawBrightness`: sky light dimmed by the time of day.
    pub fn daylight(&self, pos: Pos) -> u8 {
        let (sky, block) = self.w.view.light(pos).unwrap_or((0, 0));
        sky.saturating_sub(self.w.view.sky_darken()).max(block)
    }

    pub fn block_light(&self, pos: Pos) -> u8 {
        self.w.view.light(pos).map_or(0, |(_, block)| block)
    }

    pub fn at(&self, pos: Pos) -> State {
        self.w.get(pos)
    }

    /// Whether the block at `pos` is loaded and air.
    pub fn empty(&self, pos: Pos) -> bool {
        self.w
            .view
            .state(pos)
            .is_some_and(|s| self.w.flag(s, flag::AIR))
    }

    pub fn number(&self, state: State, key: &str) -> u32 {
        self.w.prop(state, key).parse().unwrap_or(0)
    }

    pub fn set_number(&self, state: State, key: &str, value: u32) -> State {
        self.w.with(state, key, &value.to_string())
    }

    pub fn default_of(&self, block: &str) -> State {
        self.w
            .data
            .states
            .default_state(block)
            .unwrap_or(self.w.data.air)
    }

    /// How many blocks of the same block stand in a row from `pos` toward `side`, up to `most`.
    pub fn run(&self, side: Side, most: u32) -> u32 {
        let mut at = self.pos;
        let mut n = 0;
        while n < most {
            at = side.from(at);
            if !self.w.same_block(self.at(at), self.state) {
                break;
            }
            n += 1;
        }
        n
    }

    pub fn survives(&self, pos: Pos, state: State) -> bool {
        can_survive(&self.w, state, pos)
    }

    pub fn change(&self, cause: Cause, blocks: Vec<(Pos, State)>) -> Change {
        Change {
            cause,
            from: self.pos,
            blocks,
        }
    }

    /// Growth, which a plugin can cancel.
    pub fn grow(&self, blocks: Vec<(Pos, State)>) -> Reaction {
        Reaction {
            changes: vec![self.change(Cause::Grow, blocks)],
            ..Reaction::default()
        }
    }

    /// The block at hand melts, dies or dries into `state`, which a plugin can cancel.
    pub fn fade(&self, state: State) -> Reaction {
        Reaction {
            changes: vec![self.change(Cause::Fade, vec![(self.pos, state)])],
            ..Reaction::default()
        }
    }

    /// Spread to another place, which a plugin can cancel.
    pub fn spread(&self, blocks: Vec<(Pos, State)>) -> Reaction {
        Reaction {
            changes: vec![self.change(Cause::Spread, blocks)],
            ..Reaction::default()
        }
    }
}
