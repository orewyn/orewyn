//! Walking about, as `WaterAvoidingRandomStrollGoal` of 26.4.1: now and then to a random
//! block that it can stand on and that holds no water.
//!
//! `ponytail:` the first block that will do, where vanilla takes the one that the mob likes
//! best (grass and light). Upgrade path: the walk target values, with the block tags.

use orewyn_shared::ai::block_of;
use orewyn_shared::ai::goals::{Flag, Flags, Goal, reduced_tick_delay};

use super::{Body, Wanted};

/// One chance in this many ticks.
const INTERVAL: u32 = 120;
/// The blocks to each side, and up and down.
const RADIUS: [i32; 2] = [10, 7];
const TRIES: usize = 10;

pub(super) struct Stroll {
    speed: f32,
    one_in: u32,
}

impl Stroll {
    pub(super) const fn new(speed: f32) -> Self {
        Self::every(speed, INTERVAL)
    }

    /// One that sets off on one chance in `interval` ticks.
    pub(super) const fn every(speed: f32, interval: u32) -> Self {
        Self {
            speed,
            one_in: interval,
        }
    }
}

impl Goal<Body> for Stroll {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, body: &mut Body) -> bool {
        body.chance(reduced_tick_delay(self.one_in))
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
