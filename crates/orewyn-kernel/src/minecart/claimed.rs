//! The tick of the carts that a plugin moves. The core moves none of them; what their kinds do
//! besides riding, and what harms them, stays here
//! ([ADR-4072](../../../../docs/adr/ADR-4072-a-plugin-moves-the-minecarts.md)).

use std::collections::BTreeSet;

use orewyn_shared::world::{CartKind, ChunkPos};

use super::{Cart, rail, uuid_of};
use crate::kernel::blocks::react::Watched;
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::claims::{CartState, ClaimedCart};
use crate::kernel::entities::Gravity;
use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::tick::State;

/// The most carts that one call gets
/// ([ADR-2934](../../../../docs/adr/ADR-2934-a-long-batch-is-cut-by-count.md)).
const BATCH: usize = 256;

impl Cart {
    /// The comparator signal of the slots that slow the cart.
    fn fill(&self, chunks: &WorldChunks) -> Option<u8> {
        let items = chunks.live.items.as_deref();
        let format = items.and_then(|i| i.format.as_ref());
        let waits = format.is_some_and(|f| f.has_loot(&self.nbt));
        let slows = matches!(self.kind, CartKind::Chest | CartKind::Hopper { .. });
        self.signal(items).filter(|_| slows && !waits)
    }

    fn claimed(&self, world: &str, number: u64, chunks: &WorldChunks) -> ClaimedCart {
        let push = match self.kind {
            CartKind::Furnace { fuel, push } if fuel > 0 => push.into(),
            _ => [0.0; 3],
        };
        ClaimedCart {
            uuid: uuid_of(world, number),
            kind: self.kind.id(),
            state: CartState {
                position: self.position,
                velocity: self.velocity,
                yaw: self.yaw,
                pitch: self.pitch,
                on_ground: self.on_ground,
                flipped: self.flipped,
                push,
                collided: false,
            },
            weightless: matches!(self.gravity, Gravity::Off),
            ridden: false,
            fill: self.fill(chunks),
        }
    }

    /// Takes the move that the plugin made, or stays as it is without one. Returns whether a
    /// powered activator rail was under the cart.
    fn ridden_by_plugin(&mut self, chunks: &WorldChunks, moved: Option<CartState>) -> bool {
        self.begin_tick();
        let water = self.in_water(chunks);
        let track = rail::at(chunks, rail::under(chunks, self.position));
        if track.is_some() {
            self.stand();
        }
        if let Some(moved) = moved {
            let dy = moved.position[1] - self.position[1];
            self.position = moved.position;
            self.velocity = moved.velocity;
            (self.yaw, self.pitch) = (moved.yaw, moved.pitch);
            (self.on_ground, self.flipped) = (moved.on_ground, moved.flipped);
            if let CartKind::Furnace { fuel, .. } = self.kind
                && fuel > 0
            {
                let push = moved.push.into();
                self.kind = CartKind::Furnace { fuel, push };
            }
            self.impact.sideways = moved.collided;
            self.fall(dy, water);
        }
        let activated = self.rode_over(track.as_ref());
        self.burn();
        activated
    }
}

impl State {
    /// Gives the carts of the `active` chunks of `world` to the plugin that moves them, if one
    /// does, and takes their moves.
    pub(crate) fn ride_claimed_carts(
        &mut self,
        world: &str,
        active: &BTreeSet<ChunkPos>,
        watched: &Watched,
    ) {
        let Some((owner, carts)) = self.claimed_carts(world, active) else {
            return;
        };
        for batch in carts.chunks(BATCH) {
            let asked = batch.iter().map(|(_, cart)| cart.clone()).collect();
            let answered = match self.lend(world, owner, Ask::Minecarts(asked)) {
                Some(Done::Moves(moves)) => moves,
                _ => Vec::new(),
            };
            self.in_world(world, watched, |reactor| {
                let mut answered = answered.into_iter();
                for &(id, _) in batch {
                    let moved = answered.next();
                    let ride = |cart: &mut Cart, chunks: &WorldChunks| {
                        cart.ridden_by_plugin(chunks, moved)
                    };
                    reactor.editor.move_cart(id, ride);
                }
            });
        }
    }

    /// The plugin that moves the carts, and those that it moves in `world` in this tick.
    fn claimed_carts(
        &mut self,
        world: &str,
        active: &BTreeSet<ChunkPos>,
    ) -> Option<(u16, Vec<(u64, ClaimedCart)>)> {
        let chunks = self.chunks.get_mut(world)?;
        let owner = chunks.ticks.claimed.minecarts()?;
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let ids = Editor::new(chunks, changed).riding_carts(active);
        let chunks = &*chunks;
        let seen = |id| chunks.carts.get(id).map(|c| c.claimed(world, id, chunks));
        let mut carts: Vec<(u64, ClaimedCart)> = ids
            .into_iter()
            .filter_map(|id| Some((id, seen(id)?)))
            .collect();
        for (number, cart) in &mut carts {
            let vehicle = self.tracking.cart_id(world, *number);
            cart.ridden = vehicle.is_some_and(|v| !self.entities.riding.riders(v).is_empty());
        }
        (!carts.is_empty()).then_some((owner, carts))
    }
}
