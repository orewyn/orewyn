//! The flight of a firework rocket in one tick, as in vanilla. It speeds up and climbs, and slides
//! along the blocks that it runs into.

use orewyn_shared::world::physics::{BlockReader, Physics};

use super::flight::{Flight, add};
use super::struck::{Hit, Struck};

/// How much faster along the ground, and higher, each tick makes a rocket.
pub(super) const SPEED_UP: f64 = 1.15;
pub(super) const LIFT: f64 = 0.04;

impl Flight {
    pub(super) fn climb(
        &mut self,
        blocks: &dyn BlockReader,
        physics: &dyn Physics,
        targets: &[orewyn_shared::world::physics::Aabb],
        angled: bool,
    ) -> Option<Hit> {
        if !angled {
            // A rocket against a wall stops speeding up.
            let faster = if self.pressed { 1.0 } else { SPEED_UP };
            let [x, y, z] = self.velocity;
            self.velocity = [x * faster, y + LIFT, z * faster];
        }
        let from = self.position;
        let to = add(from, self.velocity);
        let mut hit = physics
            .clip(blocks, from.into(), to.into())
            .map(|point| Hit::Block(Struck::at(from, point.into())));
        let end = match hit {
            Some(Hit::Block(struck)) => struck.point,
            _ => to,
        };
        if let Some((_, index)) = self.entity_on_way(blocks, physics, from, end, targets) {
            hit = Some(Hit::Entity(index));
        }
        let motion = self.velocity.into();
        let moved = <[f64; 3]>::from(physics.collide(blocks, self.body(), motion, 0.0, false));
        self.pressed = [0, 2]
            .iter()
            .any(|&a| (moved[a] - self.velocity[a]).abs() > 1.0e-7);
        self.position = add(from, moved);
        if matches!(hit, Some(Hit::Block(_))) {
            self.met = self.velocity;
        }
        hit
    }
}
