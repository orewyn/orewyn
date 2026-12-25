//! Running away when hurt, as `PanicGoal` of 26.4.1: to a random block near by.

use orewyn_shared::ai::block_of;
use orewyn_shared::ai::goals::{Flag, Flags, Goal};

use super::{Body, Wanted};

/// The blocks to each side, and up and down.
const RADIUS: [i32; 2] = [5, 4];
const TRIES: usize = 10;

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
        let [x, y, z] = block_of(body.feet);
        let [side, height] = RADIUS;
        let targets = (0..TRIES)
            .map(|_| {
                let mut near = |r: i32| body.random.next_between(-r, r);
                [x + near(side), y + near(height), z + near(side)]
            })
            .collect();
        body.wanted = Some(Wanted::Stroll(targets, self.speed));
        body.walking = true;
    }

    fn stop(&mut self, body: &mut Body) {
        body.wanted = Some(Wanted::Stay);
    }
}
