//! Staying with its owner, as `FollowOwnerGoal` of 26.4.1: from 10 blocks away it walks up
//! to 2 blocks, and from 12 it jumps to a place near them.

use orewyn_shared::ai::block_of;
use orewyn_shared::ai::goals::{Flag, Flags, Goal, reduced_tick_delay};

use super::{Body, Wanted};

const START: f64 = 10.0;
const STOP: f64 = 2.0;
const TELEPORT: f64 = 12.0;
const SPEED: f32 = 1.0;
/// The ticks between two looks at where the owner went.
const REPATH: u32 = 10;
/// The places that it tries to jump to: up to 3 blocks to each side of the owner, but not
/// within 1 of them, and 1 up or down.
const TRIES: usize = 10;

#[derive(Default)]
pub(super) struct FollowOwner {
    wait: u32,
}

impl Goal<Body> for FollowOwner {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look])
    }

    fn can_use(&mut self, body: &mut Body) -> bool {
        let far = |at| body.distance_sq(at) >= START * START;
        !body.sitting && body.owner.is_some_and(far)
    }

    fn can_continue(&mut self, body: &mut Body) -> bool {
        let far = |at| body.distance_sq(at) > STOP * STOP;
        !body.sitting && body.owner.is_some_and(far)
    }

    fn start(&mut self, _: &mut Body) {
        self.wait = 0;
    }

    fn stop(&mut self, body: &mut Body) {
        body.wanted = Some(Wanted::Stay);
        body.look = None;
    }

    fn tick(&mut self, body: &mut Body) {
        let Some(owner) = body.owner else {
            return;
        };
        let teleports = body.distance_sq(owner) >= TELEPORT * TELEPORT;
        if !teleports {
            // A player's eyes are this high.
            body.look = Some([owner[0], owner[1] + 1.62, owner[2]]);
        }
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        self.wait = reduced_tick_delay(REPATH);
        body.wanted = Some(if teleports {
            Wanted::Teleport(places(body, owner))
        } else {
            Wanted::Follow(owner, SPEED)
        });
    }
}

fn places(body: &mut Body, owner: [f64; 3]) -> Vec<[i32; 3]> {
    let [x, y, z] = block_of(owner);
    let mut places = Vec::new();
    for _ in 0..TRIES {
        let dx = body.random.next_between(-3, 3);
        let dz = body.random.next_between(-3, 3);
        if dx.abs() >= 2 || dz.abs() >= 2 {
            let dy = body.random.next_between(-1, 1);
            places.push([x + dx, y + dy, z + dz]);
        }
    }
    places
}
