//! What ends an action before anything looks at it.

use crate::model::ClientAction;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Whether a dead player may still do this: it can talk and close what it has open, and
/// nothing in the world.
fn while_dead(action: &ClientAction) -> bool {
    matches!(
        action,
        ClientAction::Chat(_)
            | ClientAction::Command(_)
            | ClientAction::Pong(_)
            | ClientAction::Payload(_)
            | ClientAction::DialogAnswer(_)
            | ClientAction::SignAnswer(_)
            | ClientAction::MessageClick(_)
            | ClientAction::CustomClick(_)
            | ClientAction::ResourcePack(_)
            | ClientAction::MenuClosed(_)
            | ClientAction::MenuText(_)
            | ClientAction::AnswerRefused(_)
            | ClientAction::ContainerClosed(_)
    )
}

impl State {
    /// Whether the action is over before anything else looks at it: the respawn button, what
    /// a dead player may not do, and a move that does not count, as none does in bed.
    pub(super) fn gated(&mut self, player: EntityId, action: &ClientAction) -> bool {
        if *action == ClientAction::Respawn {
            self.respawn(player);
            return true;
        }
        self.deaths.is_dead(player) && !while_dead(action)
            || matches!(action, ClientAction::Move(_))
                && (self.ignores_moves(player) || self.rest.is_asleep(player))
    }
}
