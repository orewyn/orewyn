//! A minecart that a player places from the hand.

use crate::model::UseOnBlock;
use crate::model::item::ItemStack;
use orewyn_shared::world::CartKind;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Places the minecart that the held item stands for. Returns whether it is one.
    pub(super) fn cart_from_hand(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
        held: &ItemStack,
        creative: bool,
    ) -> bool {
        let Some(cart) = CartKind::of(&held.kind.name) else {
            return false;
        };
        if self.place_cart(player, used.block, cart) {
            self.used_cart(player, hotbar, &held.kind.name, creative);
            self.swing(player, used.hand);
        }
        true
    }
}
