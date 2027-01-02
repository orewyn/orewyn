//! One tick of each minecart.

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::physics::Physics;
use orewyn_shared::world::{CartKind, ChunkPos};

use super::rail::{self, Kind, Rail};
use super::ride::Ride;
use super::{Cart, Impact, block_of, chunk_at};
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;

/// Turns the cart into the way that it went.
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
    /// On a powered activator rail the cart shakes.
    fn shake(&mut self) {
        let wobble = &mut self.wobble;
        if wobble.hurt_time == 0 {
            wobble.hurt_dir = -wobble.hurt_dir;
            wobble.hurt_time = 10;
            wobble.damage = 50.0;
            wobble.changed = true;
        }
    }

    /// Forgets what the last tick left.
    pub(super) fn begin_tick(&mut self) {
        self.wobble.changed = false;
        self.wobble.calm();
        self.impact = Impact::default();
    }

    /// Whether the cart is in water.
    pub(super) fn in_water(&self, chunks: &WorldChunks) -> bool {
        let state = chunks.state(block_of(self.position));
        state.is_some_and(|s| chunks.is_water(s))
    }

    /// What the activator rail that the cart rode over does to it. Returns whether one that
    /// is powered was under it.
    pub(super) fn rode_over(&mut self, track: Option<&Rail>) -> bool {
        let Some(&Rail {
            kind: Kind::Activator(powered),
            ..
        }) = track
        else {
            return false;
        };
        if powered && self.kind == CartKind::Plain {
            self.shake();
        }
        self.activate(powered);
        powered
    }

    /// Returns whether a powered activator rail is under the cart.
    fn tick(&mut self, chunks: &WorldChunks, physics: &dyn Physics) -> bool {
        self.begin_tick();
        let (from, old_yaw) = (self.position, self.yaw);
        let water = self.in_water(chunks);
        let ride = Ride {
            chunks,
            physics,
            water,
        };
        self.velocity[1] -= self.gravity.of(if water { 0.005 } else { 0.04 });
        let pos = rail::under(chunks, self.position);
        let track = rail::at(chunks, pos);
        match &track {
            Some(track) => ride.along(self, pos, track),
            None => ride.off_rails(self),
        }
        let activated = self.rode_over(track.as_ref());
        face(self, from, old_yaw);
        self.burn();
        activated
    }
}

impl Editor<'_> {
    /// Moves the carts in the `active` chunks by one tick, in the order in which they
    /// appeared, and lets the carts that meet push each other. A plugin that moves the carts
    /// does so in their place (`ride_claimed_carts`).
    pub(crate) fn step_carts(&mut self, active: &BTreeSet<ChunkPos>) {
        if self.chunks.ticks.claimed.minecarts().is_some() {
            return;
        }
        let Some(physics) = self.chunks.providers.physics.as_ref().map(Arc::clone) else {
            return;
        };
        for id in self.riding_carts(active) {
            self.step_cart(id, &*physics);
        }
    }

    /// The carts that move in this tick: those in the `active` chunks that sit on nothing.
    pub(super) fn riding_carts(&self, active: &BTreeSet<ChunkPos>) -> Vec<u64> {
        let carts = &self.chunks.carts;
        let moves = |(id, cart): &(u64, &Cart)| {
            let at = chunk_at(cart.position);
            !carts.held.contains(id) && active.contains(&at) && self.chunks.full(at).is_some()
        };
        carts.iter().filter(moves).map(|(id, _)| id).collect()
    }

    fn step_cart(&mut self, id: u64, physics: &dyn Physics) {
        self.move_cart(id, |cart, chunks| cart.tick(chunks, physics));
    }

    /// Moves the cart `id` as `ride` says, which returns whether a powered activator rail is
    /// under it, and does what follows a move.
    pub(super) fn move_cart(
        &mut self,
        id: u64,
        ride: impl FnOnce(&mut Cart, &WorldChunks) -> bool,
    ) {
        let Some(mut cart) = self.chunks.carts.take(id) else {
            return;
        };
        let at = cart.position;
        let from = chunk_at(at);
        let before = cart.saved_bits();
        let activated = ride(&mut cart, self.chunks);
        let exploded = self.after_move(id, &mut cart, activated);
        let mut to = chunk_at(cart.position);
        // ponytail: a cart waits at the edge of what is loaded, where vanilla's goes on
        // into a chunk that does not tick. Upgrade path: hold carts of chunks that are not full.
        if to != from && self.chunks.full(to).is_none() {
            cart.position = at;
            to = from;
        }
        // A cart at rest leaves its chunk as it was saved.
        if exploded || cart.wobble.changed || cart.saved_bits() != before {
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
