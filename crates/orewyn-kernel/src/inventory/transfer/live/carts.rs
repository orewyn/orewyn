//! The hopper carts of a running instance.

use std::sync::Arc;

use super::{Running, State};
use crate::kernel::inventory::transfer::cart_tick;
use crate::kernel::minecart::block_of;

impl State {
    /// Ticks the hopper carts that a player keeps active.
    pub(super) fn tick_hopper_carts(&mut self) {
        let carts: Vec<(String, u64, [f64; 3])> = self
            .chunks
            .iter()
            .flat_map(|(name, c)| {
                let carts = c.carts.hoppers().into_iter();
                carts.map(|(cart, at)| (name.clone(), cart, at))
            })
            .collect();
        for (world, cart, at) in carts {
            let [x, _, z] = block_of(at);
            if !self.activity.in_footprint(&world, x, z) {
                continue;
            }
            let items = Arc::clone(&self.inventories.data);
            let mut store = Running {
                state: self,
                world: &world,
                items,
            };
            cart_tick::tick_cart(&mut store, cart);
        }
    }
}
