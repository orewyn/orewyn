//! The hand with which a player uses an item: eating, drinking, drawing, blocking and the
//! like. The client walks slowly meanwhile, and others see the use
//! ([ADR-0801](../../../../docs/adr/ADR-0699-others-see-every-item-use.md)).

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{EquipmentSlot, GameMode, Hand};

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

    /// The hand with which a player uses an item that it still holds. A player who
    /// switches away sends no release, so the hand is looked at. The dead and spectators
    /// use nothing.
    pub(crate) fn used_hand(&self, player: EntityId) -> Option<Hand> {
        let hand = self
            .eating_hand(player)
            .or_else(|| self.draw_hand(player))
            .or_else(|| self.emptying_hand(player))
            .or_else(|| self.held_use_hand(player))
            .or_else(|| self.charge_hand(player))
            .or_else(|| self.block_hold_hand(player))
            .or_else(|| self.shield_hand(player))?;
        // Asked last: nearly every player uses nothing, and these look the player up.
        let uses = !self.deaths.is_dead(player) && self.mode_of(player) != GameMode::Spectator;
        uses.then_some(hand)
    }

    /// The hand of the shield that is up and still held.
    fn shield_hand(&self, player: EntityId) -> Option<Hand> {
        let (_, hand) = self.melee.fighters.get(&player)?.raised?;
        let held = self.item_in(player, hand.slot());
        (held.as_deref() == Some("minecraft:shield")).then_some(hand)
    }

    /// Notes in each player's stance the hand in use, which tracking shows to others.
    pub(crate) fn show_used_hands(&mut self) {
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for player in players {
            let hand = self.used_hand(player);
            self.body(player).stance.hand = hand;
        }
    }
}
