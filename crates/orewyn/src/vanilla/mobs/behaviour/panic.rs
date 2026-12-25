//! Running away when hurt, as `PanicGoal` of 26.4.1: to a random block near by.

use orewyn_shared::ai::goals::{Flag, Flags, Goal};

use super::{Body, Wanted};

/// The blocks to each side, and up and down.
const RADIUS: [i32; 2] = [5, 4];

pub(super) struct Panic {
    speed: f32,
}

impl Panic {
    pub(super) const fn new(speed: f32) -> Self {
        Self { speed }
    }
}

impl Goal<Body> for Panic {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, body: &mut Body) -> bool {
        body.hurt
    }

    fn can_continue(&mut self, body: &mut Body) -> bool {
        body.walking
    }

    fn start(&mut self, body: &mut Body) {
        body.walk_near(RADIUS, self.speed);
    }

    fn stop(&mut self, body: &mut Body) {
        body.wanted = Some(Wanted::Stay);
    }
}
