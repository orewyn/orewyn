//! What an action does when no plugin watches its event, so it raises none.

use std::collections::BTreeMap;

use super::merged;
use crate::kernel::blocks::uses_item;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{ClientAction, Hand, Movement};

impl State {
    pub(super) fn apply_unwatched(
        &mut self,
        player: EntityId,
        action: ClientAction,
        last: &mut BTreeMap<EntityId, Movement>,
    ) {
        if matches!(action, ClientAction::Dig(_)) || uses_item(&action) {
            // The reach check needs the position of the moves before the action.
            self.catch_up(last, player);
            if let ClientAction::UseItem(u) = action {
                self.raise_shield(player, u.hand);
            }
            let _ = self.block_action(player, None, &action);
        } else if matches!(
            action,
            ClientAction::ContainerClick(_) | ClientAction::PlaceRecipe(_)
        ) {
            self.catch_up(last, player);
            self.screen_action(player, &action);
        } else if let ClientAction::VehicleMove(m) = action {
            self.steer_boat(player, m.to);
        } else if let ClientAction::Move(m) = action {
            let checked = self.physics_of(player).is_some()
                || m.position.is_some_and(|to| self.leaves_border(player, to));
            if checked {
                // Each packet is checked on its own, in order. A refusal
                // holds the player, so the moves behind it are dropped.
                self.catch_up(last, player);
                if let Err(why) = self.checked_move(player, &m) {
                    tracing::debug!(exception.message = %why, "a move was refused");
                }
                return;
            }
            let m = last.get(&player).map_or(m, |p| merged(*p, m));
            last.insert(player, m);
        } else if let ClientAction::Attack { target } = action {
            self.catch_up(last, player);
            self.melee_attack(player, target, None);
        } else if action == ClientAction::Swing {
            self.swing(player, Hand::Main);
        } else if let ClientAction::Chat(message) = action {
            self.chat_now(player, &message);
        } else if let ClientAction::Command(line) = action {
            // The sender has been told why a command did not run.
            let _ = self.run_command(Some(player), &line);
        }
    }
}
