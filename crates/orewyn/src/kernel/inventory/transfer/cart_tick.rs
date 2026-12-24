//! The tick of a hopper cart, which moves items as a hopper block does.

use super::Store;
use super::holder::Holder;
use super::hopper::{fill_from, gather};
use crate::kernel::minecart::{HEIGHT, WIDTH, block_of};

/// One tick of the hopper cart `cart` (`MinecartHopper.tryConsumeItems`): one move each tick,
/// with no wait, unless an activator rail stopped it.
pub(super) fn tick_cart<S: Store>(store: &mut S, cart: u64) {
    let Some([x, y, z]) = store.chunks().and_then(|c| c.carts.enabled_hopper(cart)) else {
        return;
    };
    let Some(own) = Holder::of_cart(store, cart) else {
        return;
    };
    // The hopper sits half a block above the foot of the cart.
    let above = block_of([x, y + 1.5, z]);
    let area = [
        [x - 0.5, y + 11.0 / 16.0, z - 0.5],
        [x + 0.5, y + 2.0, z + 0.5],
    ];
    if fill_from(store, own, None, above, area) {
        return;
    }
    // And what lies against the cart itself.
    let reach = WIDTH / 2.0 + 0.25;
    let area = [
        [x - reach, y, z - reach],
        [x + reach, y + HEIGHT, z + reach],
    ];
    if let Some(mut own) = Holder::of_cart(store, cart) {
        gather(store, &mut own, None, area);
    }
}
