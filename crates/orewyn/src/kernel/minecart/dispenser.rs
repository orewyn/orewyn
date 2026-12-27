//! The cart that a dispenser puts on a rail.

use orewyn_shared::world::CartKind;
use orewyn_shared::world::behaviour::{BlockView, Pos, Side};

use super::{Cart, rail};
use crate::kernel::chunks::WorldChunks;

impl WorldChunks {
    /// A dispenser at `from` puts a cart of `kind` in front: on the rail there, or over the
    /// rail below if there is air. Returns whether it did.
    pub(crate) fn dispense_cart(&mut self, from: Pos, facing: Side, kind: CartKind) -> bool {
        let front = facing.from(from);
        let lift = if let Some(track) = rail::at(self, front) {
            if track.ascending.is_some() { 0.6 } else { 0.1 }
        } else {
            let air = self.state(front).zip(self.registry());
            if !air.is_some_and(|(id, r)| r.is_air(id)) {
                return false;
            }
            let Some(track) = rail::at(self, Side::Down.from(front)) else {
                return false;
            };
            if facing != Side::Down && track.ascending.is_some() {
                -0.4
            } else {
                -0.9
            }
        };
        // Vanilla measures 1.125 blocks from the middle of the dispenser, not a block.
        let position = std::array::from_fn(|axis| {
            let step = f64::from(front[axis] - from[axis]);
            match axis {
                1 => f64::from(front[axis]) + lift,
                _ => f64::from(from[axis]) + 0.5 + step * 1.125,
            }
        });
        self.add_cart(position, kind);
        true
    }

    /// A new cart of `kind` at rest at `position`.
    pub(crate) fn add_cart(&mut self, position: [f64; 3], kind: CartKind) -> u64 {
        let mut cart = Cart::at(position);
        cart.kind = kind;
        let number = self.carts.add(cart);
        self.touch(super::chunk_at(position));
        number
    }
}
