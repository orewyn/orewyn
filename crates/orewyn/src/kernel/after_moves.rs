//! Actions that need the position of the moves before them.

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

    /// Runs an action that no plugin decides on but that needs the position of the moves
    /// before it, for its reach or its distances. Returns whether `action` was one.
    pub(super) fn after_moves(
        &mut self,
        player: EntityId,
        last: &mut BTreeMap<EntityId, Movement>,
        action: &ClientAction,
    ) -> bool {
        match *action {
            ClientAction::PickBlock { pos, data } => {
                self.catch_up(last, player);
                self.pick_block(player, pos, data);
            }
            // A watched use waits for the plugins, as a watched attack does.
            ClientAction::UseEntity { target, hand }
                if !self.watched("orewyn:player/interact-entity")
                    || self.hit_target(player, target).is_none() =>
            {
                self.catch_up(last, player);
                self.use_entity(player, target, hand, None);
            }
            ClientAction::RequestStatistics => {
                self.catch_up(last, player);
                self.send_statistics(player);
            }
            _ => return false,
        }
        true
    }
}
