//! Sitting on command, as `SitWhenOrderedToGoal` of 26.4.1: while its owner told it to,
//! nothing else moves it.

use orewyn_shared::ai::goals::{Flag, Flags, Goal};

use super::{Body, Wanted};

pub(super) struct Sit;

impl Goal<Body> for Sit {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, body: &mut Body) -> bool {
        body.sitting
    }

    fn start(&mut self, body: &mut Body) {
        body.wanted = Some(Wanted::Stay);
    }
}
