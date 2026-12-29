//! Where riders sit on a vehicle, and the minecarts and boats that sit themselves. None of those
//! is an entity of the store: each lives with its chunk
//! ([ADR-2734](../../../../docs/adr/ADR-2734-selectors-and-riding-reach-chunk-entities.md)).

use super::Hull;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Where a rider of a minecart sits above the foot of the cart, as in vanilla.
const CART_SEAT: f64 = 0.1875;

impl State {
    /// How far above the foot of a vehicle its riders sit, before the drop of a player.
    pub(super) fn seat_height(&self, vehicle: EntityId, hull: Hull) -> f64 {
        if self.tracking.cart_world(vehicle).is_some() {
            CART_SEAT
        } else {
            hull.height
        }
    }

    /// Holds the minecarts and boats that sit on something, so that they do not move by
    /// themselves until the next call.
    pub(super) fn hold_seated(&mut self) {
        let riding = &self.entities.riding;
        let seated: Vec<EntityId> = riding
            .vehicles()
            .flat_map(|v| riding.riders(v).iter().copied())
            .collect();
        let tracked = &self.tracking;
        let carts: Vec<_> = seated
            .iter()
            .filter_map(|&r| tracked.cart_world(r))
            .collect();
        let boats: Vec<_> = seated
            .iter()
            .filter_map(|&r| tracked.boat_world(r))
            .collect();
        for (world, chunks) in &mut self.chunks {
            let of_world = |all: &[(String, u64)]| {
                let found = all.iter().filter(|(w, _)| w == world);
                found.map(|&(_, number)| number).collect()
            };
            chunks.carts.held = of_world(&carts);
            chunks.boats.held = of_world(&boats);
        }
    }
}
