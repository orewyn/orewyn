//! The blocks of a world as the rules of getting off read them, and what those rules need
//! to know of a rider and its vehicle.

use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};

use super::Hull;
use super::spots::{self, Ground, Leaver, PLAYER_POSES, Rule, Vehicle};
use crate::kernel::entities::Entity;
use crate::kernel::movement::Loaded;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The animals that are ridden as horses are.
const HORSES: [&str; 9] = [
    "camel",
    "camel_husk",
    "donkey",
    "horse",
    "llama",
    "mule",
    "skeleton_horse",
    "trader_llama",
    "zombie_horse",
];

struct Blocks<'a> {
    blocks: Loaded<'a>,
    physics: &'a dyn Physics,
}

impl Ground for Blocks<'_> {
    fn top(&self, [x, y, z]: [i32; 3], climbed_counts: bool) -> Option<f64> {
        let state = self.blocks.block(x, y, z)?;
        // `ponytail:` an open trapdoor that is not over a ladder counts in a minecart's rule
        // too, where vanilla leaves it out.
        if !climbed_counts && self.physics.climbable(state) {
            return None;
        }
        let tops = self.physics.boxes(state).iter();
        tops.map(|b| <[f64; 3]>::from(b.max)[1]).reduce(f64::max)
    }

    fn free(&self, body: Aabb) -> bool {
        self.physics.is_free(&self.blocks, body)
    }

    fn water(&self, pos: [i32; 3]) -> bool {
        self.physics
            .water_height(&self.blocks, pos.into())
            .is_some()
    }

    fn lava(&self, [x, y, z]: [i32; 3]) -> bool {
        let state = self.blocks.block(x, y, z);
        state.is_some_and(|s| self.physics.is_lava(s))
    }
}

impl State {
    /// Where `rider` stands once it left `vehicle`, whose box `hull` is: on top of it in a
    /// world that has no physics.
    pub(super) fn dismount_spot(&self, rider: EntityId, vehicle: EntityId, hull: Hull) -> [f64; 3] {
        let [x, y, z] = hull.position;
        let top = [x, y + hull.height, z];
        let entity = self.entities.all.get(&rider);
        let world = entity
            .map(Entity::world)
            .or_else(|| self.members.get(&rider));
        let Some(chunks) = world.and_then(|w| self.chunks.get(w)) else {
            return top;
        };
        let Some(physics) = chunks.providers.physics.as_deref() else {
            return top;
        };
        let (rule, yaw) = self.rule_of(vehicle);
        let from = Vehicle {
            rule,
            position: hull.position,
            width: hull.width,
            height: hull.height,
            yaw,
        };
        let Some(leaver) = self.leaver(rider) else {
            return top;
        };
        let ground = Blocks {
            blocks: Loaded::new(Some(chunks)),
            physics,
        };
        spots::spot(&ground, from, leaver)
    }

    fn leaver(&self, rider: EntityId) -> Option<Leaver> {
        let build = self.build_of(rider)?;
        let player = self.members.contains_key(&rider);
        let yaw = match self.entities.all.get(&rider) {
            Some(e) => e.rotation[0],
            None => self.activity.positions.get(&rider)?.yaw,
        };
        let left = self.worlds.with_row(rider, |r| r.info.main_hand == "left");
        Some(Leaver {
            width: build.width,
            poses: if player { PLAYER_POSES } else { &[] },
            height: build.height,
            yaw,
            left_handed: left == Some(true),
        })
    }

    /// The rule of `vehicle`, and where it looks.
    fn rule_of(&self, vehicle: EntityId) -> (Rule, f32) {
        if let Some(e) = self.entities.all.get(&vehicle) {
            let name = e.kind.info().map_or("", |k| k.name);
            let rule = match name {
                "strider" => Rule::Strider,
                "happy_ghast" => Rule::Top,
                _ if HORSES.contains(&name) => Rule::Horse,
                _ if super::points::is_animal(name) => Rule::Animal,
                _ => Rule::Top,
            };
            return (rule, e.rotation[0]);
        }
        if let Some((world, number)) = self.tracking.boat_world(vehicle) {
            let chunks = self.chunks.get(&world);
            if let Some(boat) = chunks.and_then(|c| c.boats.get(number)) {
                return (Rule::Boat, boat.yaw);
            }
        }
        if let Some((world, number)) = self.tracking.cart_world(vehicle) {
            let chunks = self.chunks.get(&world);
            if let Some(cart) = chunks.and_then(|c| c.carts.get(number)) {
                let flipped = cart.flipped;
                return (Rule::Minecart { flipped }, cart.yaw);
            }
        }
        (Rule::Top, 0.0)
    }
}
