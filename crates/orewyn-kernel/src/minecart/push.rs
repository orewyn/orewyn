//! Carts that are pushed: by other carts, by players and by armour stands.

use super::{Cart, Carts, HEIGHT, WIDTH, chunk_at};
use orewyn_shared::world::CartKind;
use orewyn_shared::world::physics::Aabb;

/// How far around itself a cart looks for what it meets.
const AROUND: f64 = 0.200_000_002_980_232_24;

impl Cart {
    pub(crate) fn body(&self) -> Aabb {
        Aabb::of_entity(self.position.into(), WIDTH, HEIGHT)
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

fn furnace(cart: &Cart) -> bool {
    matches!(cart.kind, CartKind::Furnace { .. })
}

/// Two carts in line share their speed and part.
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
    let (first_burns, second_burns) = (furnace(first), furnace(second));
    // A furnace cart passes its motion on and keeps nearly all of it.
    if first_burns != second_burns {
        let (taker, giver, sign) = if second_burns {
            (first, second, -1.0)
        } else {
            (second, first, 1.0)
        };
        let theirs = giver.velocity;
        let mine = taker.velocity;
        taker.velocity = [mine[0] * 0.2, mine[1], mine[2] * 0.2];
        taker.add_motion(theirs[0] + sign * x, theirs[2] + sign * z);
        giver.velocity = [theirs[0] * 0.95, theirs[1], theirs[2] * 0.95];
        return;
    }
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
        let reach = cart.body().expanded([AROUND, 0.0, AROUND].into());
        let reach = reach.expanded([-AROUND, 0.0, -AROUND].into());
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

    /// Cuts `moved` short where another cart is in the way: carts are solid to a cart that moves.
    /// The cart that moves is not in the store.
    // ponytail: the carts after the blocks, where vanilla clips each axis against both at once, and
    // players and mobs are not in the way. Upgrade path: entity boxes in `vanilla:physics`.
    pub(super) fn stop_at(&self, body: Aabb, moved: [f64; 3]) -> [f64; 3] {
        /// How far boxes may overlap and still only touch.
        const EPSILON: f64 = 1.0e-7;
        let order = if moved[0].abs() < moved[2].abs() {
            [1, 2, 0]
        } else {
            [1, 0, 2]
        };
        let mut cut = moved;
        let near: Vec<[[f64; 3]; 2]> = self
            .around(chunk_at(body.min.into()))
            .filter_map(|id| self.all.get(&id).map(Cart::body))
            .map(|other| [other.min, other.max].map(<[f64; 3]>::from))
            .collect();
        let [mut low, mut high] = [body.min, body.max].map(<[f64; 3]>::from);
        for axis in order {
            for [other_low, other_high] in &near {
                let beside = (0..3).filter(|&a| a != axis).any(|a| {
                    high[a] - EPSILON <= other_low[a] || low[a] + EPSILON >= other_high[a]
                });
                if beside {
                    continue;
                }
                let gap = if cut[axis] > 0.0 {
                    other_low[axis] - high[axis]
                } else {
                    other_high[axis] - low[axis]
                };
                if cut[axis] > 0.0 && gap >= -EPSILON {
                    cut[axis] = cut[axis].min(gap);
                } else if cut[axis] < 0.0 && gap <= EPSILON {
                    cut[axis] = cut[axis].max(gap);
                }
            }
            low[axis] += cut[axis];
            high[axis] += cut[axis];
        }
        cut
    }

    /// Adds `push` to the speed of cart `id`. Returns where the cart is.
    pub(crate) fn shove(&mut self, id: u64, push: [f64; 3]) -> Option<[f64; 3]> {
        let cart = self.all.get_mut(&id)?;
        cart.velocity = std::array::from_fn(|a| cart.velocity[a] + push[a]);
        Some(cart.position)
    }

    /// Parts the empty carts from the armour stand at `at` whose box is `stand`, and returns
    /// what the stand gets of it along x and z.
    pub(crate) fn push_stand(&mut self, at: [f64; 3], stand: Aabb) -> [f64; 2] {
        /// The square of how near the feet of both are.
        const NEAR: f64 = 0.2;
        let mut got = [0.0; 2];
        for cart in self.all.values_mut() {
            let far: f64 = (0..3).map(|a| (cart.position[a] - at[a]).powi(2)).sum();
            let empty = matches!(cart.kind, CartKind::Plain);
            if !empty || far > NEAR || !cart.body().intersects(&stand) {
                continue;
            }
            if let Some((x, z)) = cart.away(at) {
                cart.add_motion(-x, -z);
                got = [got[0] + x / 4.0, got[1] + z / 4.0];
            }
        }
        got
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
