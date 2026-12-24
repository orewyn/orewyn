//! One tick of each minecart (`OldMinecartBehavior`).

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::physics::Physics;
use orewyn_shared::world::{CartKind, ChunkPos};

use super::rail::{self, Kind};
use super::ride::Ride;
use super::{Cart, Impact, block_of, chunk_at};
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;

/// Turns the cart into the way that it went (the end of `OldMinecartBehavior.tick`).
#[allow(
    clippy::cast_possible_truncation,
    reason = "degrees, as vanilla rounds them"
)]
fn face(cart: &mut Cart, [from_x, _, from_z]: [f64; 3], old_yaw: f32) {
    let [x, _, z] = cart.position;
    let (dx, dz) = (from_x - x, from_z - z);
    cart.pitch = 0.0;
    if dx * dx + dz * dz > 0.001 {
        cart.yaw = (dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32;
        if cart.flipped {
            cart.yaw += 180.0;
        }
    }
    let turn = (cart.yaw - old_yaw).rem_euclid(360.0);
    if (170.0..190.0).contains(&turn) {
        cart.yaw += 180.0;
        cart.flipped = !cart.flipped;
    }
    cart.yaw %= 360.0;
}

impl Cart {
    /// The wobble of a hit fades.
    fn calm(&mut self) {
        if self.hurt_time > 0 {
            self.hurt_time -= 1;
            self.changed = true;
        }
        if self.damage > 0.0 {
            self.damage -= 1.0;
            self.changed = true;
        }
    }

    /// `Minecart.activateMinecart` on a powered activator rail: it shakes.
    fn shake(&mut self) {
        if self.hurt_time == 0 {
            self.hurt_dir = -self.hurt_dir;
            self.hurt_time = 10;
            self.damage = 50.0;
            self.changed = true;
        }
    }

    /// Returns whether a powered activator rail is under the cart.
    fn tick(&mut self, chunks: &WorldChunks, physics: &dyn Physics) -> bool {
        let mut activated = false;
        self.changed = false;
        self.calm();
        self.impact = Impact::default();
        let (from, old_yaw) = (self.position, self.yaw);
        let water = chunks
            .state(block_of(self.position))
            .is_some_and(|s| chunks.is_water(s));
        let ride = Ride {
            chunks,
            physics,
            water,
        };
        self.velocity[1] -= if water { 0.005 } else { 0.04 };
        let pos = rail::under(chunks, self.position);
        match rail::at(chunks, pos) {
            Some(track) => {
                ride.along(self, pos, &track);
                if let Kind::Activator(powered) = track.kind {
                    if powered && self.kind == CartKind::Plain {
                        self.shake();
                    }
                    self.activate(powered);
                    activated = powered;
                }
            }
            None => ride.off_rails(self),
        }
        face(self, from, old_yaw);
        self.burn();
        activated
    }
}

impl Editor<'_> {
    /// Moves the carts in the `active` chunks by one tick, in the order in which they
    /// appeared, and lets the carts that meet push each other.
    pub(crate) fn step_carts(&mut self, active: &BTreeSet<ChunkPos>) {
        let Some(physics) = self.chunks.providers.physics.as_ref().map(Arc::clone) else {
            return;
        };
        let ids: Vec<u64> = self.chunks.carts.all.keys().copied().collect();
        for id in ids {
            self.step_cart(id, active, &*physics);
        }
    }

    fn step_cart(&mut self, id: u64, active: &BTreeSet<ChunkPos>, physics: &dyn Physics) {
        let Some(before) = self.chunks.carts.all.get(&id) else {
            return;
        };
        let from = chunk_at(before.position);
        if !active.contains(&from) || self.chunks.full(from).is_none() {
            return;
        }
        let Some(mut cart) = self.chunks.carts.take(id) else {
            return;
        };
        let at = cart.position;
        let before = cart.saved_bits();
        let activated = cart.tick(self.chunks, physics);
        let exploded = self.step_tnt_cart(id, &mut cart, activated);
        if !exploded {
            self.scorch(id, &mut cart);
        }
        let mut to = chunk_at(cart.position);
        // ponytail: a cart waits at the edge of what is loaded, where vanilla's goes on
        // into a chunk that does not tick. Upgrade path: hold carts of chunks that are not full.
        if to != from && self.chunks.full(to).is_none() {
            cart.position = at;
            to = from;
        }
        // A cart at rest leaves its chunk as it was saved.
        if exploded || cart.changed || cart.saved_bits() != before {
            self.chunks.touch(from);
            self.chunks.touch(to);
        }
        let below = !self
            .chunks
            .inside_height(block_of(cart.position)[1].saturating_add(64))
            && cart.position[1] < 0.0;
        if !below && !exploded {
            self.chunks.carts.put(id, cart);
            self.chunks.carts.push_from(id);
        }
    }
}
