//! The order of moves and what follows them, and actions that raise no event of their own.

use std::collections::BTreeMap;

use crate::kernel::store::EntityId;
use crate::model::{ClientAction, Movement};

use crate::kernel::tick::State;

impl State {
    /// Applies the merged move of a player before what depends on its position.
    pub(crate) fn catch_up(&mut self, last: &mut BTreeMap<EntityId, Movement>, player: EntityId) {
        if let Some(m) = last.remove(&player) {
            self.apply_movement(player, &m);
        }
    }

    /// Whatever follows a move starts from where it led, also within one tick.
    pub(super) fn catch_up_before(
        &mut self,
        last: &mut BTreeMap<EntityId, Movement>,
        player: EntityId,
        action: &ClientAction,
    ) {
        if !matches!(action, ClientAction::Move(_)) {
            self.catch_up(last, player);
        }
    }

    /// Runs an action that no plugin decides on. Returns whether `action` was one.
    pub(super) fn after_moves(&mut self, player: EntityId, action: &ClientAction) -> bool {
        match *action {
            ClientAction::PickBlock { pos, data } => self.pick_block(player, pos, data),
            // A watched use waits for the plugins, as a watched attack does.
            ClientAction::UseEntity {
                target,
                hand,
                height,
            } if !self.watched("orewyn:player/interact-entity")
                || self.hit_target(player, target).is_none() =>
            {
                self.use_entity(player, target, (hand, height), None);
            }
            ClientAction::RequestStatistics => self.send_statistics(player),
            _ => return false,
        }
        true
    }
}
