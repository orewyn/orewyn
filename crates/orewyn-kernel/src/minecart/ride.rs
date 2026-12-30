//! How one cart moves in one tick, on a rail and off it. The order of the operations is
//! vanilla's, so that the floating-point results are the same.

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};

use super::rail::{self, Kind, Rail};
use super::{Cart, HEIGHT, WIDTH, block_of};
use crate::kernel::chunks::WorldChunks;

/// The least motion that the physics did not allow, which counts as a collision.
const BLOCKED: f64 = 1.0e-5;
/// The square of the length below which a move may leave a cart where it is.
const SHORT: f64 = 1.0e-7;
/// Vanilla's `0.95f` as a double.
const AIR_DRAG: f64 = 0.95_f32 as f64;
const SLOPE: f64 = 0.007_812_5;

struct Blocks<'a>(&'a WorldChunks);

impl BlockReader for Blocks<'_> {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        self.0.state([x, y, z])
    }
}

fn length(x: f64, z: f64) -> f64 {
    (x * x + z * z).sqrt()
}

/// What one tick of one cart reads.
pub(super) struct Ride<'a> {
    pub(super) chunks: &'a WorldChunks,
    pub(super) physics: &'a dyn Physics,
    pub(super) water: bool,
}

impl Ride<'_> {
    /// Collides with the blocks, and stops the speed on the axes that hit.
    fn travel(&self, cart: &mut Cart, motion: [f64; 3]) {
        let body = Aabb::of_entity(cart.position.into(), WIDTH, HEIGHT);
        let moved = self.physics.collide(
            &Blocks(self.chunks),
            body,
            motion.into(),
            0.0,
            cart.on_ground,
        );
        let moved = self.chunks.carts.stop_at(body, moved.into());
        // A step too short to matter is not taken when the blocks cut the rest of it off.
        let square = |v: [f64; 3]| v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
        if square(moved) > SHORT || square(motion) - square(moved) < SHORT {
            for (at, by) in cart.position.iter_mut().zip(moved) {
                *at += by;
            }
        }
        let mut below = false;
        let axes = cart.velocity.iter_mut().zip(motion.into_iter().zip(moved));
        for (axis, (velocity, (want, got))) in axes.enumerate() {
            if (want - got).abs() >= BLOCKED {
                *velocity = 0.0;
                below |= axis == 1 && want < 0.0;
            }
        }
        cart.on_ground = below;
        cart.impact.sideways = [0, 2]
            .into_iter()
            .any(|a| (motion[a] - moved[a]).abs() >= BLOCKED);
        cart.fall(moved[1], self.water);
        if rail::at(self.chunks, block_of(cart.position)).is_none() {
            let factor = self.speed_factor(cart.position);
            cart.velocity[0] *= factor;
            cart.velocity[2] *= factor;
        }
    }

    /// What soul sand and honey keep of the speed of what moves on them.
    fn speed_factor(&self, [x, y, z]: [f64; 3]) -> f64 {
        let slows = |p: [f64; 3]| {
            let state = self.chunks.state(block_of(p))?;
            let name = self.chunks.registry()?.block_name(state)?;
            matches!(name, "minecraft:soul_sand" | "minecraft:honey_block").then_some(0.4_f32)
        };
        let factor = slows([x, y, z]).or_else(|| slows([x, y - 0.500_001, z]));
        factor.map_or(1.0, f64::from)
    }

    /// A cart that is off the rails.
    pub(super) fn off_rails(&self, cart: &mut Cart) {
        let max = cart.max_speed(self.water);
        let [x, y, z] = cart.velocity;
        cart.velocity = [x.clamp(-max, max), y, z.clamp(-max, max)];
        if cart.on_ground {
            cart.velocity = cart.velocity.map(|v| v * 0.5);
        }
        self.travel(cart, cart.velocity);
        if !cart.on_ground {
            cart.velocity = cart.velocity.map(|v| v * AIR_DRAG);
        }
    }

    /// A cart that runs along a rail.
    pub(super) fn along(&self, cart: &mut Cart, pos: Pos, track: &Rail) {
        // A rail catches a cart, however far it fell onto it.
        cart.stand();
        let [x, y, z] = cart.position;
        let before = rail::on_track(self.chunks, [x, y, z]);
        let mut height = f64::from(pos[1]);
        let powered = track.kind == Kind::Powered(true);
        let brakes = track.kind == Kind::Powered(false);
        let slope = if self.water { SLOPE * 0.2 } else { SLOPE };
        if let Some(up) = track.ascending {
            let (axis, by) = match up {
                "east" => (0, -slope),
                "west" => (0, slope),
                "north" => (2, slope),
                _ => (2, -slope),
            };
            cart.velocity[axis] += by;
            height += 1.0;
        }
        steer(cart, track);
        if brakes {
            let [vx, _, vz] = cart.velocity;
            cart.velocity = if length(vx, vz) < 0.03 {
                [0.0; 3]
            } else {
                [vx * 0.5, 0.0, vz * 0.5]
            };
        }
        cart.position = snap(pos, track, [x, height, z]);
        let max = cart.max_speed(self.water);
        let [vx, _, vz] = cart.velocity;
        self.travel(cart, [vx.clamp(-max, max), 0.0, vz.clamp(-max, max)]);
        follow_slope(cart, pos, track);
        self.settle(cart, pos, before);
        if powered {
            self.boost(cart, pos, track);
        }
    }

    /// The drag, the speed that the height gives and the turn into the next block.
    fn settle(&self, cart: &mut Cart, [i, _, k]: Pos, before: Option<[f64; 3]>) {
        cart.slow(self.water, self.chunks.live.items.as_deref());
        let after = rail::on_track(self.chunks, cart.position);
        if let (Some(after), Some(before)) = (after, before) {
            let gain = (before[1] - after[1]) * 0.05;
            let [vx, vy, vz] = cart.velocity;
            let speed = length(vx, vz);
            if speed > 0.0 {
                let by = (speed + gain) / speed;
                cart.velocity = [vx * by, vy, vz * by];
            }
            cart.position[1] = after[1];
        }
        let [x, _, z] = block_of(cart.position);
        if x != i || z != k {
            let [vx, vy, vz] = cart.velocity;
            let speed = length(vx, vz);
            cart.velocity = [speed * f64::from(x - i), vy, speed * f64::from(z - k)];
        }
    }

    /// What a powered rail adds, or the start that it gives a cart against a block.
    fn boost(&self, cart: &mut Cart, pos: Pos, track: &Rail) {
        let [vx, vy, vz] = cart.velocity;
        let speed = length(vx, vz);
        if speed > 0.01 {
            cart.velocity[0] += vx / speed * 0.06;
            cart.velocity[2] += vz / speed * 0.06;
            return;
        }
        let [x, y, z] = pos;
        let conducts = |at: Pos| {
            let state = self.chunks.state(at);
            state.is_some_and(|s| self.chunks.conducts(s))
        };
        let (mut vx, mut vz) = (vx, vz);
        let flat = track.ascending.is_none() && track.exits[0][0] != 0;
        let straight = track.ascending.is_none() && track.exits[0][2] != 0;
        if flat && track.exits[1][0] != 0 {
            if conducts([x - 1, y, z]) {
                vx = 0.02;
            } else if conducts([x + 1, y, z]) {
                vx = -0.02;
            }
        } else if straight && track.exits[1][2] != 0 {
            if conducts([x, y, z - 1]) {
                vz = 0.02;
            } else if conducts([x, y, z + 1]) {
                vz = -0.02;
            }
        } else {
            return;
        }
        cart.velocity = [vx, vy, vz];
    }
}

/// Turns the speed along the rail, toward the end that it points to.
fn steer(cart: &mut Cart, track: &Rail) {
    let [a, b] = track.exits;
    let (mut dx, mut dz) = (f64::from(b[0] - a[0]), f64::from(b[2] - a[2]));
    let len = length(dx, dz);
    let [vx, vy, vz] = cart.velocity;
    if vx * dx + vz * dz < 0.0 {
        (dx, dz) = (-dx, -dz);
    }
    let speed = length(vx, vz).min(2.0);
    cart.velocity = [speed * dx / len, vy, speed * dz / len];
}

/// Puts the cart on the line between the ends of the rail.
fn snap(pos: Pos, track: &Rail, [x, y, z]: [f64; 3]) -> [f64; 3] {
    let [[x0, _, z0], [x1, _, z1]] = rail::ends(pos, track);
    let (dx, dz) = (x1 - x0, z1 - z0);
    let t = if dx == 0.0 {
        z - f64::from(pos[2])
    } else if dz == 0.0 {
        x - f64::from(pos[0])
    } else {
        ((x - x0) * dx + (z - z0) * dz) * 2.0
    };
    [x0 + dx * t, y, z0 + dz * t]
}

/// Steps the cart down when it left the block at the low end of a slope.
fn follow_slope(cart: &mut Cart, [i, _, k]: Pos, track: &Rail) {
    let [x, _, z] = block_of(cart.position);
    let at = |e: [i32; 3]| e[1] != 0 && x - i == e[0] && z - k == e[2];
    if let Some(end) = track.exits.into_iter().find(|&e| at(e)) {
        cart.position[1] += f64::from(end[1]);
    }
}
