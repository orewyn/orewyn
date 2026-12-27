//! The actions of a client that only move items.

use crate::model::{ClientAction, GameMode};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Takes the actions that only move items and raise no event. Returns whether the action
    /// was one of those.
    pub(crate) fn item_action(&mut self, player: EntityId, action: &ClientAction) -> bool {
        if changes_items(action) && self.game_mode(player) == GameMode::Spectator {
            // As a click: nothing moves, and the client is shown what is true.
            self.show_window(player);
            return true;
        }
        match action {
            ClientAction::HeldSlot(slot) => {
                // A watched switch waits for its event, which it raises either way.
                if !self.ask_slot(player) {
                    self.inventory(player).selected = (*slot).min(8);
                }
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
            ClientAction::EditBook { slot, pages, title } => {
                self.edit_book(player, *slot, pages, title.as_deref());
            }
            ClientAction::SelectTrade(index) => self.select_trade(player, *index),
            ClientAction::SelectInBundle { slot, index } => {
                self.select_in_bundle(player, *slot, *index);
            }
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

/// Whether the action moves or spends items through the hands or an open screen, which a
/// spectator may not, also through a screen that it opened before (#1944). Clicks, recipes
/// and drops check this themselves.
fn changes_items(action: &ClientAction) -> bool {
    matches!(
        action,
        ClientAction::SwapHands
            | ClientAction::ContainerButton { .. }
            | ClientAction::ContainerSlotState { .. }
            | ClientAction::SelectTrade(_)
            | ClientAction::SetBeacon { .. }
    )
}
