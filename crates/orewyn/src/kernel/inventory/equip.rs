//! A right click that puts on what is in a hand, as vanilla's `Equippable` does. The client
//! does the same on its own, so the instance has to follow.

use crate::model::item::ItemStack;
use crate::model::{EquipmentSlot, GameMode, Hand};

use super::{HOTBAR, Inventory, OFF_HAND, WORN, layout};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Whether what the item in `from` would take off has the curse of binding.
    fn bound_where_it_would_go(&self, player: EntityId, from: usize) -> bool {
        let Some(inventory) = self.inventories.players.get(&player) else {
            return false;
        };
        let held = inventory.own.get(from).and_then(Option::as_ref);
        let to = held.and_then(|h| h.kind.equip).and_then(layout::worn_slot);
        let worn = to.and_then(|to| inventory.own.get(to)?.as_ref());
        worn.is_some_and(|w| self.binds(w))
    }

    /// Swaps the item in a hand with what is worn in its slot, if a right click wears it.
    ///
    /// `ponytail:` a changed `equippable` component of a stack is not read, as for a click in
    /// the inventory screen. Upgrade path: typed components, with the item components of 0.3.
    pub(crate) fn equip_held(&mut self, player: EntityId, hand: Hand, hotbar: u8) {
        let mode = self.game_mode(player);
        if mode == GameMode::Spectator {
            return;
        }
        let from = match hand {
            Hand::Main => HOTBAR + usize::from(hotbar),
            Hand::Off => OFF_HAND,
        };
        let worn_bound = self.bound_where_it_would_go(player, from);
        if worn_bound && mode != GameMode::Creative {
            return;
        }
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
    /// Where the player's window keeps a slot of the body.
    pub(crate) fn index_of(&self, slot: EquipmentSlot) -> usize {
        match slot {
            EquipmentSlot::MainHand => HOTBAR + usize::from(self.selected),
            EquipmentSlot::OffHand => OFF_HAND,
            EquipmentSlot::Head => WORN.start,
            EquipmentSlot::Chest => WORN.start + 1,
            EquipmentSlot::Legs => WORN.start + 2,
            EquipmentSlot::Feet => WORN.start + 3,
            // A player has neither: no slot of the window.
            EquipmentSlot::Body | EquipmentSlot::Saddle => usize::MAX,
        }
    }

    /// The stack in a slot of the body, to change it.
    pub(crate) fn shown_mut(&mut self, slot: EquipmentSlot) -> Option<&mut ItemStack> {
        let at = self.index_of(slot);
        self.own.get_mut(at)?.as_mut()
    }

    /// What others see in a slot of the body.
    pub(crate) fn shown(&self, slot: EquipmentSlot) -> Option<&ItemStack> {
        if slot == EquipmentSlot::MainHand {
            return self.held();
        }
        self.own.get(self.index_of(slot))?.as_ref()
    }
}
