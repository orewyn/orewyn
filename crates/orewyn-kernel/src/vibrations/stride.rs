//! The steps and the landings of walkers.

use orewyn_shared::world::vibrations::Vibration;

use super::line::block_of;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// How much of a step one block of walking makes, as vanilla counts them.
const STEPS_PER_BLOCK: f64 = 0.6;

/// The farthest a move goes on foot; a longer one is a teleport.
const LONGEST: f64 = 8.0;

/// The block that feet at `at` stand in, such as a carpet, and the one under them.
fn under(at: [f64; 3]) -> [[i32; 3]; 2] {
    [block_of(at), block_of([at[0], at[1] - 0.2, at[2]])]
}

impl State {
    /// A walker moved on the ground from `from` to `to`: it makes a step every block and
    /// two thirds.
    pub(crate) fn strode(&mut self, world: &str, id: EntityId, from: [f64; 3], to: [f64; 3]) {
        if self.vibrations.quiet(world) {
            return;
        }
        let far = (to[0] - from[0]).hypot(to[2] - from[2]);
        if far <= 0.0 || far > LONGEST {
            return;
        }
        let stride = self.vibrations.strides.entry(id).or_insert(0.0);
        *stride += far * STEPS_PER_BLOCK;
        if *stride < 1.0 {
            return;
        }
        *stride = stride.fract();
        self.vibrate(world, Vibration::Step, to, Some(id), &under(to));
    }

    /// The steps and the landing of one move of a player, from one position to another,
    /// with whether it stood on the ground before and after.
    pub(crate) fn sounded(
        &mut self,
        player: EntityId,
        (from, to): ([f64; 3], [f64; 3]),
        (stood, stands): (bool, bool),
    ) {
        let Some(world) = self.members.get(&player) else {
            return;
        };
        if self.vibrations.quiet(world) || !stands {
            return;
        }
        let world = world.clone();
        let body = self.bodies.get(&player);
        if body.is_some_and(|b| b.stance.swimming) || self.is_flying(player) {
            return;
        }
        if stood {
            self.strode(&world, player, from, to);
        } else {
            self.thudded(&world, player, to);
        }
    }

    /// Something came down on the ground at `at` after a fall or a jump.
    pub(crate) fn thudded(&mut self, world: &str, id: EntityId, at: [f64; 3]) {
        self.vibrate(world, Vibration::HitGround, at, Some(id), &under(at));
    }
}
