//! The distance and jump counters, by the rules of vanilla's `ServerPlayer`.

use orewyn_shared::world::physics::BlockReader as _;

use crate::kernel::combat::Travel;
use crate::kernel::partition::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Stance;

/// How far the eyes of a standing player are above its feet.
const EYES: f64 = 1.62;
/// The blocks that vanilla's `#climbable` tag holds.
const CLIMBABLE: [&str; 9] = [
    "minecraft:ladder",
    "minecraft:vine",
    "minecraft:scaffolding",
    "minecraft:weeping_vines",
    "minecraft:weeping_vines_plant",
    "minecraft:twisting_vines",
    "minecraft:twisting_vines_plant",
    "minecraft:cave_vines",
    "minecraft:cave_vines_plant",
];

/// What the counters of one move depend on.
pub(crate) struct Step {
    pub from: Position,
    pub to: Position,
    /// The stance before a landing ended a glide.
    pub stance: Stance,
    pub was_on_ground: bool,
    pub on_ground: bool,
}

#[allow(clippy::cast_possible_truncation, reason = "a distance; saturates")]
fn centimetres(squared: f64) -> i32 {
    (squared.sqrt() * 100.0).round() as i32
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
        let registry = world.and_then(|w| self.chunks.get(w)?.registry());
        let name = registry.zip(self.state_at(player, at));
        let name = name.and_then(|(r, s)| r.block_name(s));
        name.is_some_and(|n| CLIMBABLE.contains(&n))
    }

    // complexity: 21, from before the limit (#1446)
    pub(crate) fn count_move(&mut self, player: EntityId, step: &Step) {
        let [fx, fy, fz] = step.from.block();
        let [x, y, z] = step.to.block();
        let (dx, dy, dz) = (x - fx, y - fy, z - fz);
        if step.was_on_ground && !step.on_ground && dy > 0.0 {
            self.custom(player, "minecraft:jump", 1);
            self.jumped(player, step.stance.sprinting);
        }
        let flat = centimetres(dx.mul_add(dx, dz * dz));
        let all = centimetres(dy.mul_add(dy, dx.mul_add(dx, dz * dz)));
        let stance = step.stance;
        let costs = if stance.swimming {
            Some(Travel::Swimming)
        } else if self.water_at(player, [x, y + EYES, z]) {
            Some(Travel::Submerged)
        } else if self.water_at(player, [x, y, z]) {
            Some(Travel::Wading)
        } else {
            (step.on_ground && stance.sprinting && !self.climbable_at(player, [x, y, z]))
                .then_some(Travel::Sprinting)
        };
        if let Some(travel) = costs {
            self.travelled(player, travel, [dx, dy, dz]);
        }
        let (key, distance) = if stance.swimming {
            ("minecraft:swim_one_cm", all)
        } else if self.water_at(player, [x, y + EYES, z]) {
            ("minecraft:walk_under_water_one_cm", all)
        } else if self.water_at(player, [x, y, z]) {
            ("minecraft:walk_on_water_one_cm", flat)
        } else if self.climbable_at(player, [x, y, z]) {
            #[allow(clippy::cast_possible_truncation, reason = "a distance; saturates")]
            let up = (dy * 100.0).round() as i32;
            ("minecraft:climb_one_cm", up)
        } else if step.on_ground {
            let key = if stance.sprinting {
                "minecraft:sprint_one_cm"
            } else if stance.sneaking {
                "minecraft:crouch_one_cm"
            } else {
                "minecraft:walk_one_cm"
            };
            (key, flat)
        } else if stance.gliding {
            ("minecraft:aviate_one_cm", all)
        } else if flat > 25 {
            ("minecraft:fly_one_cm", flat)
        } else {
            return;
        };
        if distance > 0 {
            self.custom(player, key, distance);
        }
    }
}
