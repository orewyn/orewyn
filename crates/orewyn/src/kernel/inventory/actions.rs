//! The actions of a client that only move items.

use crate::model::ClientAction;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Takes the actions that only move items and raise no event. Returns whether the action
    /// was one of those.
    pub(crate) fn item_action(&mut self, player: EntityId, action: &ClientAction) -> bool {
        match action {
            ClientAction::HeldSlot(slot) => {
                self.inventory(player).selected = (*slot).min(8);
                // It raises an event too.
                return false;
            }
            ClientAction::CreativeSlot { slot, item } => {
                self.creative_slot(player, *slot, item.as_ref());
            }
            ClientAction::ContainerClosed(window) => self.client_closed(player, *window),
            ClientAction::ContainerButton { window, button } => {
                self.container_button(player, *window, *button);
            }
            ClientAction::AnvilName(name) => self.name_anvil_item(player, name),
            ClientAction::SelectTrade(index) => self.select_trade(player, *index),
            ClientAction::SetBeacon { primary, secondary } => {
                self.set_beacon(player, *primary, *secondary);
            }
            ClientAction::ContainerSlotState {
                window,
                slot,
                enabled,
            } => self.set_slot_state(player, *window, *slot, *enabled),
            // A watched swap waits for its event.
            ClientAction::SwapHands if !self.watched("orewyn:player/swap-hands") => {
                self.swap_hands(player, None);
            }
            ClientAction::Drop { all } => self.drop_held(player, *all),
            ClientAction::ReleaseItem => self.release_item(player),
            ClientAction::Stab => self.stab(player),
            _ => return self.book_action(player, action),
        }
        true
    }
}
