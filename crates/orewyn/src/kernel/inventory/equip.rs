//! A right click that puts on what is in a hand, as vanilla's `Equippable` does. The client
//! does the same on its own, so the instance has to follow.

use crate::model::item::ItemStack;
use crate::model::{EquipmentSlot, GameMode, Hand};

use super::{HOTBAR, Inventory, OFF_HAND, WORN, layout};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Swaps the item in a hand with what is worn in its slot, if a right click wears it.
    ///
    /// `ponytail:` a changed `equippable` component and the curse of binding of a stack are not
    /// read, as for a click in the inventory screen. Upgrade path: typed components, with the
    /// item components of 0.3.
    pub(crate) fn equip_held(&mut self, player: EntityId, hand: Hand, hotbar: u8) {
        let mode = self.game_mode(player);
        if mode == GameMode::Spectator {
            return;
        }
        let from = match hand {
            Hand::Main => HOTBAR + usize::from(hotbar),
            Hand::Off => OFF_HAND,
        };
        let own = &mut self.inventory(player).own;
        let Some(held) = own.get(from).and_then(Option::as_ref) else {
            return;
        };
        let kind = &held.kind;
        let slot = kind.equip.filter(|_| kind.swappable);
        let Some(to) = slot.and_then(layout::worn_slot) else {
            return;
        };
        match &own[to] {
            Some(worn) if worn.same_as(held) => return,
            // Creative keeps what it puts on, unless it takes something off.
            None if mode == GameMode::Creative => own[to] = Some(held.clone()),
            _ => own.swap(from, to),
        }
        self.show_window(player);
    }
}

impl Inventory {
    /// What others see in a slot of the body.
    pub(crate) fn shown(&self, slot: EquipmentSlot) -> Option<&ItemStack> {
        let at = match slot {
            EquipmentSlot::MainHand => return self.held(),
            EquipmentSlot::OffHand => OFF_HAND,
            EquipmentSlot::Head => WORN.start,
            EquipmentSlot::Chest => WORN.start + 1,
            EquipmentSlot::Legs => WORN.start + 2,
            EquipmentSlot::Feet => WORN.start + 3,
        };
        self.own.get(at)?.as_ref()
    }
}
