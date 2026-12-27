//! Whether a player is using an item: eating, drinking, drawing or blocking.
//! The client walks slowly meanwhile.

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{EquipmentSlot, Hand};

impl State {
    /// The name of the item in a hand, if a use that began in hotbar slot `hotbar` can go
    /// on with it: a main hand that switched away cannot.
    pub(crate) fn still_held(&self, player: EntityId, hand: Hand, hotbar: u8) -> Option<String> {
        match hand {
            Hand::Off => self.item_in(player, EquipmentSlot::OffHand),
            Hand::Main => self
                .inventories
                .players
                .get(&player)
                .filter(|inventory| inventory.selected == hotbar)
                .and_then(|_| self.item_in(player, EquipmentSlot::MainHand)),
        }
    }

    /// Whether a player uses an item that it still holds. A player who
    /// switches away sends no release, so the hand is looked at.
    pub(crate) fn uses_item(&self, player: EntityId) -> bool {
        let shield = self
            .melee
            .fighters
            .get(&player)
            .and_then(|f| f.raised)
            .is_some_and(|(_, hand)| {
                let slot = match hand {
                    Hand::Main => EquipmentSlot::MainHand,
                    Hand::Off => EquipmentSlot::OffHand,
                };
                self.item_in(player, slot).as_deref() == Some("minecraft:shield")
            });
        shield
            || self.eats(player)
            || self.draws(player)
            || self.empties(player)
            || self.uses_held(player)
    }
}
