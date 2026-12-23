//! A right click that puts on what is in a hand, as vanilla's `Equippable` does. The client
//! does the same on its own, so the instance has to follow.

use orewyn_model::{GameMode, Hand};

use super::{HOTBAR, OFF_HAND, layout};
use crate::store::EntityId;
use crate::tick::State;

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
