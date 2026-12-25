//! Running from a player near by, as `AvoidEntityGoal` of 26.4.1: to a block farther from
//! them. Nobody in creative mode or in a peaceful world frightens.
//!
//! `ponytail:` it sees through walls, where vanilla needs a line of sight. Upgrade path: the
//! sight of players as mobs' senses.

use orewyn_shared::ai::block_of;
use orewyn_shared::ai::goals::{Flag, Flags, Goal};

use super::{Body, Wanted};

/// The blocks within which a player frightens.
const RANGE: f64 = 8.0;
/// The blocks above and below within which they do.
const HEIGHT: f64 = 3.0;
/// The blocks to each side, and up and down.
const RADIUS: [i32; 2] = [16, 7];
const TRIES: usize = 10;

pub(super) struct Flee {
    speed: f32,
    from: [f64; 3],
}

impl Flee {
    pub(super) const fn new(speed: f32) -> Self {
        Self {
            speed,
            from: [0.0; 3],
        }
    }
}

impl Goal<Body> for Flee {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, body: &mut Body) -> bool {
        let y = body.feet[1];
        let near = body.nearest(RANGE, |p| !p.harmless && (p.feet[1] - y).abs() <= HEIGHT);
        near.map(|p| self.from = p.feet).is_some()
    }

    fn can_continue(&mut self, body: &mut Body) -> bool {
        body.walking
    }

    fn start(&mut self, body: &mut Body) {
        let [x, y, z] = block_of(body.feet);
        let [side, height] = RADIUS;
        let from = block_of(self.from);
        let far =
            |[a, _, c]: [i32; 3]| i64::from(a - from[0]).pow(2) + i64::from(c - from[2]).pow(2);
        let here = far([x, y, z]);
        let targets: Vec<[i32; 3]> = (0..TRIES * 3)
            .map(|_| {
                let mut near = |r: i32| body.random.next_between(-r, r);
                [x + near(side), y + near(height), z + near(side)]
            })
            .filter(|&t| far(t) > here)
            .take(TRIES)
            .collect();
        body.walking = !targets.is_empty();
        body.wanted = Some(Wanted::Stroll(targets, self.speed));
    }

    fn stop(&mut self, body: &mut Body) {
        body.wanted = Some(Wanted::Stay);
    }
}
