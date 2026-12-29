//! The minecarts of the simulation.
//!
//! test surface: tests drive one world tick by tick.

use orewyn_shared::world::CartKind;
use orewyn_shared::world::behaviour::Pos;

use crate::kernel::minecart::{Cart, block_of};
use crate::kernel::sim::Sim;
use crate::model::item::ContainerData;

impl Sim {
    /// Summons a minecart of the entity type `kind`, which then rides as any cart does.
    /// Returns whether the running world has that kind.
    pub fn summon_cart(&mut self, kind: &str, position: [f64; 3], velocity: [f64; 3]) -> bool {
        let Some(kind) = CartKind::of(kind) else {
            return false;
        };
        let mut cart = Cart::at(position);
        cart.kind = kind;
        cart.velocity = velocity;
        self.chunks.carts.add(cart);
        true
    }

    /// Fills the slots of the `n`th cart, in the order in which the carts appeared.
    pub fn fill_cart(&mut self, n: usize, data: &ContainerData) {
        let id = self.chunks.carts.iter().nth(n).map(|c| c.0);
        if let (Some(id), Some(items)) = (id, self.chunks.live.items.clone()) {
            self.chunks.set_cart_contents(id, &items, data);
        }
    }

    /// What the `n`th cart holds; `None` if there is none.
    #[must_use]
    pub fn cart_contents(&self, n: usize) -> Option<ContainerData> {
        let (_, cart) = self.chunks.carts.iter().nth(n)?;
        let items = self.chunks.live.items.as_deref()?;
        Some(cart.contents(items))
    }

    /// Gives the `n`th cart, a furnace cart, an item of fuel as a player at `from` does.
    pub fn stoke_cart(&mut self, n: usize, from: [f64; 3]) {
        let id = self.chunks.carts.iter().nth(n).map(|c| c.0);
        if let Some(cart) = id.and_then(|id| self.chunks.carts.get_mut(id)) {
            cart.stoke(Some("minecraft:coal"), from);
        }
    }

    /// Takes away the minecarts in the block at `pos`.
    pub fn remove_carts(&mut self, pos: Pos) {
        let here: Vec<u64> = self
            .chunks
            .carts
            .iter()
            .filter(|(_, c)| block_of(c.position) == pos)
            .map(|(id, _)| id)
            .collect();
        for id in here {
            self.chunks.carts.take(id);
        }
    }

    /// The position and velocity of each minecart, in the order in which they appeared.
    #[must_use]
    pub fn carts(&self) -> Vec<([f64; 3], [f64; 3], f32)> {
        self.chunks
            .carts
            .iter()
            .map(|(_, c)| (c.position, c.velocity, c.yaw))
            .collect()
    }
}
