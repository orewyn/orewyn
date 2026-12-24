//! The carts as containers: finding the ones that hold items and keeping what they hold.

use orewyn_shared::world::CartKind;
use orewyn_shared::world::physics::Aabb;

use super::{Cart, Carts, chunk_at};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::inventory::container::Kind;
use crate::model::item::{ContainerData, ItemData};

impl Carts {
    pub(crate) fn get(&self, id: u64) -> Option<&Cart> {
        self.all.get(&id)
    }

    pub(crate) fn get_mut(&mut self, id: u64) -> Option<&mut Cart> {
        self.all.get_mut(&id)
    }

    /// The oldest cart with slots whose box reaches into the block at `[min, max]`, except
    /// `skip`: a hopper cart does not take from itself.
    pub(crate) fn container_in(
        &self,
        [min, max]: [[f64; 3]; 2],
        skip: Option<u64>,
    ) -> Option<(u64, Kind)> {
        let area = Aabb { min, max };
        let near = self.around(chunk_at(min)).filter(|&id| Some(id) != skip);
        near.filter_map(|id| {
            let cart = self.all.get(&id)?;
            let kind = cart.holds()?;
            cart.body().intersects(&area).then_some((id, kind))
        })
        .min_by_key(|found| found.0)
    }

    /// The hopper carts that are enabled, with where they are.
    pub(crate) fn hoppers(&self) -> Vec<(u64, [f64; 3])> {
        let enabled = self.all.keys();
        enabled
            .filter_map(|&id| Some((id, self.enabled_hopper(id)?)))
            .collect()
    }

    /// Where the cart is, if it is a hopper cart that works.
    pub(crate) fn enabled_hopper(&self, id: u64) -> Option<[f64; 3]> {
        let cart = self.all.get(&id)?;
        let works = cart.kind == CartKind::Hopper { enabled: true };
        works.then_some(cart.position)
    }
}

impl WorldChunks {
    /// Keeps the new contents of a cart, so that the next save of its chunk has them.
    pub(crate) fn set_cart_contents(&mut self, id: u64, items: &ItemData, data: &ContainerData) {
        let Some(cart) = self.carts.get_mut(id) else {
            return;
        };
        cart.set_contents(items, data);
        let chunk = chunk_at(cart.position);
        self.touch(chunk);
    }
}
