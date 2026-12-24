//! Carts that are pushed: by other carts and by players (`AbstractMinecart.push`).

use super::{Cart, Carts, HEIGHT, WIDTH, chunk_at};
use orewyn_shared::world::physics::Aabb;

/// How far around itself a cart looks for what it meets.
const AROUND: f64 = 0.200_000_002_980_232_24;

impl Cart {
    fn body(&self) -> Aabb {
        Aabb::of_entity(self.position, WIDTH, HEIGHT)
    }

    fn add_motion(&mut self, x: f64, z: f64) {
        self.velocity[0] += x;
        self.velocity[2] += z;
    }

    /// How far a push from `other` goes, along x and z.
    fn away(&self, other: [f64; 3]) -> Option<(f64, f64)> {
        let (mut x, mut z) = (other[0] - self.position[0], other[2] - self.position[2]);
        let mut far = x * x + z * z;
        if far < f64::from(1.0e-4_f32) {
            return None;
        }
        far = far.sqrt();
        x /= far;
        z /= far;
        let scale = (1.0 / far).min(1.0);
        let tenth = f64::from(0.1_f32);
        Some((x * scale * tenth * 0.5, z * scale * tenth * 0.5))
    }

    /// A player at `player` walks into the cart.
    fn pushed_by(&mut self, player: [f64; 3]) {
        if let Some((x, z)) = self.away(player) {
            self.add_motion(-x, -z);
        }
    }
}

/// `pushOtherMinecart`: two carts in line share their speed and part.
fn collide(first: &mut Cart, second: &mut Cart, x: f64, z: f64) {
    let (dx, dz) = (
        second.position[0] - first.position[0],
        second.position[2] - first.position[2],
    );
    let len = (dx * dx + dz * dz).sqrt();
    let facing = first.yaw.to_radians();
    let along = (dx / len) * f64::from(facing.cos()) + (dz / len) * f64::from(facing.sin());
    if along.abs() < f64::from(0.8_f32) {
        return;
    }
    let (own, other) = (first.velocity, second.velocity);
    let mean = [
        f64::midpoint(own[0], other[0]),
        f64::midpoint(own[2], other[2]),
    ];
    first.velocity = [own[0] * 0.2, own[1], own[2] * 0.2];
    first.add_motion(mean[0] - x, mean[1] - z);
    second.velocity = [other[0] * 0.2, other[1], other[2] * 0.2];
    second.add_motion(mean[0] + x, mean[1] + z);
}

impl Carts {
    /// Lets each cart that cart `id` meets push away from it, after `id` moved.
    pub(super) fn push_from(&mut self, id: u64) {
        let Some(cart) = self.all.get(&id) else {
            return;
        };
        let reach = cart.body().expanded([AROUND, 0.0, AROUND]);
        let reach = reach.expanded([-AROUND, 0.0, -AROUND]);
        let mut near: Vec<u64> = self
            .around(chunk_at(cart.position))
            .filter(|&o| {
                let other = self.all.get(&o);
                o != id && other.is_some_and(|c| c.body().intersects(&reach))
            })
            .collect();
        near.sort_unstable();
        for other in near {
            // `other.push(this)`.
            let (Some(mut a), Some(mut b)) = (self.all.remove(&other), self.all.remove(&id)) else {
                return;
            };
            if let Some((x, z)) = a.away(b.position) {
                collide(&mut a, &mut b, x, z);
            }
            self.all.insert(other, a);
            self.all.insert(id, b);
        }
    }

    /// Pushes the carts that the box of a player at `position` reaches.
    pub(crate) fn push_by(&mut self, position: [f64; 3], player: Aabb) {
        for cart in self.all.values_mut() {
            if cart.body().intersects(&player) {
                cart.pushed_by(position);
            }
        }
    }
}
