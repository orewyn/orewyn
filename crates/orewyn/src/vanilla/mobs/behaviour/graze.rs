//! Eating grass, as `EatBlockGoal` of 26.4.1: now and then the mob lowers its head for
//! 40 ticks, and takes the bite 4 ticks before the end.

use orewyn_shared::ai::goals::{Flag, Flags, Goal, reduced_tick_delay};
use orewyn_shared::world::mobs::Graze as Step;

use super::{Body, Wanted};

/// The chance of 1 in this many ticks that a grown mob and a baby start.
const GROWN: u32 = 1_000;
const BABY: u32 = 50;
/// How long the head is down, and how long before its end the bite is.
const DOWN: u32 = 40;
const BITE: u32 = 4;

#[derive(Default)]
pub(super) struct Graze {
    left: u32,
}

impl Goal<Body> for Graze {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look, Flag::Jump])
    }

    fn can_use(&mut self, body: &mut Body) -> bool {
        let one_in = reduced_tick_delay(if body.baby { BABY } else { GROWN });
        body.chance(one_in) && body.grazeable
    }

    fn can_continue(&mut self, _body: &mut Body) -> bool {
        self.left > 0
    }

    fn start(&mut self, body: &mut Body) {
        self.left = reduced_tick_delay(DOWN);
        body.wanted = Some(Wanted::Stay);
        body.look = None;
        body.graze = Some(Step::Starts);
    }

    fn stop(&mut self, _body: &mut Body) {
        self.left = 0;
    }

    fn tick(&mut self, body: &mut Body) {
        self.left = self.left.saturating_sub(1);
        if self.left == reduced_tick_delay(BITE) {
            body.graze = Some(Step::Bites);
        }
    }
}
