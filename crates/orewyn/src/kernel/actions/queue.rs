//! Actions that wait for what plugins decide.

use std::collections::BTreeMap;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{ClientAction, Movement};

impl State {
    /// Queues an action that a plugin watches, to be decided in this tick.
    pub(crate) fn queue_watched(
        &mut self,
        player: EntityId,
        action: ClientAction,
        last: &mut BTreeMap<EntityId, Movement>,
    ) {
        self.actions.seq += 1;
        self.queued_hand(player, self.actions.seq, &action);
        if matches!(
            action,
            ClientAction::Attack { .. } | ClientAction::UseEntity { .. }
        ) {
            // The reach check needs the position of the moves before it.
            self.catch_up(last, player);
        }
        if matches!(action, ClientAction::Attack { .. }) {
            self.queued_attack(player, self.actions.seq);
        }
        self.actions
            .pending
            .push((player, self.actions.seq, action));
    }

    /// Queues an event that the kernel itself raises for a container screen, if a plugin
    /// watches it. It is decided in the next tick, or in this one for an action of a client
    /// that raised no event.
    pub(crate) fn raise_screen(&mut self, player: EntityId, action: ClientAction) -> bool {
        if !action.event().is_some_and(|event| self.watched(event)) {
            return false;
        }
        self.actions.seq += 1;
        self.actions
            .pending
            .push((player, self.actions.seq, action));
        true
    }
}
