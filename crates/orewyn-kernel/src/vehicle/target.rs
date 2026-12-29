//! What projectiles, blasts and fishing lines do to whichever vehicle clients know by an ID.

use super::{Harm, chunk_at};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Harms the cart or boat that clients know as `target` in `world`. Returns whether it
    /// is one.
    pub(crate) fn harm_vehicle(&mut self, world: &str, target: EntityId, harm: Harm) -> bool {
        if let Some(number) = self.tracking.cart_number(world, target.0) {
            self.damage_cart(world, number, harm);
        } else if let Some(number) = self.tracking.boat_number(world, target.0) {
            self.damage_boat(world, number, harm);
        } else {
            return false;
        }
        true
    }

    /// Adds `way` to the speed of the cart or boat that clients know as `target` in `world`.
    pub(crate) fn shove_vehicle(&mut self, world: &str, target: EntityId, way: [f64; 3]) {
        let cart = self.tracking.cart_number(world, target.0);
        let boat = self.tracking.boat_number(world, target.0);
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        if let Some(number) = cart {
            chunks.carts.shove(number, way);
        } else if let Some(boat) = boat.and_then(|number| chunks.boats.get_mut(number)) {
            boat.velocity = std::array::from_fn(|a| boat.velocity[a] + way[a]);
            let at = chunk_at(boat.position);
            chunks.touch(at);
        }
    }
}
