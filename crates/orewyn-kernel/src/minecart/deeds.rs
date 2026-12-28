//! What plugins do to minecarts.

use orewyn_shared::world::CartKind;
use uuid::Uuid;

use crate::kernel::minecart::Cart;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Fleet;

impl State {
    pub(crate) fn plugin_cart(&mut self, world: &str, at: [f64; 3], kind: CartKind) {
        if let Some(chunks) = self.chunks.get_mut(world) {
            let uuid = Fleet::<Cart>::uuid(world, chunks.add_cart(at, kind));
            self.plugin_made(uuid);
        }
    }

    pub(crate) fn push_cart(&mut self, world: &str, uuid: Uuid, velocity: [f64; 3]) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let named = |&(number, _): &(u64, &Cart)| Fleet::<Cart>::uuid(world, number) == uuid;
        let found = chunks.carts.iter().find(named).map(|(number, _)| number);
        if let Some(cart) = found.and_then(|number| chunks.carts.get_mut(number)) {
            cart.velocity = velocity;
        }
    }
}
