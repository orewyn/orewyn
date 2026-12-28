//! The slots of an online player: the inventory, what it wears and holds, the ender chest,
//! the cursor and the crafting grid of the inventory screen.

use orewyn_shared::world::item_slots as number;

use super::SlotStack;
use crate::kernel::inventory::{HOTBAR, Inventory, OFF_HAND};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

/// Where `inventory` keeps the slot of this number; `None` for one that a player lacks.
fn place(inventory: &mut Inventory, slot: u8) -> Option<&mut Option<ItemStack>> {
    let after = |first: u8| usize::from(slot.wrapping_sub(first));
    let own = |at: usize| Some(at);
    let at = match slot {
        number::CURSOR => return Some(&mut inventory.cursor),
        number::MAIN_HAND => own(HOTBAR + usize::from(inventory.selected)),
        number::OFF_HAND => own(OFF_HAND),
        // The window has the head first: 5 to 8.
        number::FEET..=number::HEAD => own(5 + usize::from(number::HEAD - slot)),
        // The hotbar comes first for `container.`, and last in the window.
        0..9 => own(HOTBAR + usize::from(slot)),
        9..36 => own(usize::from(slot)),
        _ if after(number::CRAFTING_0) < 4 => own(1 + after(number::CRAFTING_0)),
        _ => return inventory.ender.get_mut(after(number::ENDER_0)),
    };
    inventory.own.get_mut(at?)
}

impl State {
    pub(super) fn player_slots(&mut self, player: EntityId) -> Vec<SlotStack> {
        let inventory = self.inventory(player);
        (0..=u8::MAX)
            .filter_map(|slot| Some((slot, place(inventory, slot)?.clone())))
            .collect()
    }

    pub(super) fn set_player_slot(
        &mut self,
        player: EntityId,
        slot: u8,
        stack: Option<ItemStack>,
    ) -> Result<(), String> {
        // What the dead carried is dropped already.
        if self.deaths.is_dead(player) {
            return Err("the player is dead".to_owned());
        }
        if let Some(held) = place(self.inventory(player), slot) {
            *held = stack;
        }
        self.show_window(player);
        Ok(())
    }
}
