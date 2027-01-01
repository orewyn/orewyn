//! What a move costs in exertion, by vanilla's rules.

use orewyn_shared::world::physics::BlockReader as _;

use crate::kernel::combat::Travel;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Stance;

/// How far the eyes of a standing player are above its feet.
const EYES: f64 = 1.62;
/// What the cost of one move depends on.
pub(crate) struct Step {
    pub from: Position,
    pub to: Position,
    /// The stance before a landing ended a glide.
    pub stance: Stance,
    pub was_on_ground: bool,
    pub on_ground: bool,
}

impl State {
    /// The block state at a point of the player's world.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a block coordinate; saturates"
    )]
    fn state_at(&self, player: EntityId, at: [f64; 3]) -> Option<u32> {
        let [x, y, z] = at.map(|v| v.floor() as i32);
        self.loaded(player).block(x, y, z)
    }

    fn water_at(&self, player: EntityId, at: [f64; 3]) -> bool {
        let state = self.state_at(player, at);
        let physics = self.physics_of(player);
        state.zip(physics).is_some_and(|(s, p)| p.is_water(s))
    }

    fn climbable_at(&self, player: EntityId, at: [f64; 3]) -> bool {
        let world = self.members.get(&player);
        world.is_some_and(|w| self.climbable_block(w, at))
    }

    pub(crate) fn tell_move(&mut self, player: EntityId, step: &Step) {
        let [fx, fy, fz] = step.from.block();
        let [x, y, z] = step.to.block();
        let delta = [x - fx, y - fy, z - fz];
        if step.was_on_ground && !step.on_ground && delta[1] > 0.0 {
            self.jumped(player, step.stance.sprinting);
        }
        if let Some(travel) = self.travel_of(player, step) {
            self.travelled(player, travel, delta);
        }
    }

    /// The movement of a step that costs food, if it does.
    fn travel_of(&self, player: EntityId, step: &Step) -> Option<Travel> {
        let [x, y, z] = step.to.block();
        let stance = step.stance;
        if stance.swimming {
            return Some(Travel::Swimming);
        }
        if self.water_at(player, [x, y + EYES, z]) {
            return Some(Travel::Submerged);
        }
        if self.water_at(player, [x, y, z]) {
            return Some(Travel::Wading);
        }
        (step.on_ground && stance.sprinting && !self.climbable_at(player, [x, y, z]))
            .then_some(Travel::Sprinting)
    }
}
