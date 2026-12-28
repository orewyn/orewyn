//! What projectiles and blasts do to whichever vehicle clients know by an ID.

use super::Harm;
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
}
