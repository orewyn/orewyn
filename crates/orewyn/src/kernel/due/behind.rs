//! A client is behind while a command that the kernel cannot tell again waits for room in its
//! queue. Such commands are kept and sent in order, and nothing overtakes them. One that
//! falls too far behind is disconnected
//! ([ADR-0659](../../../../docs/adr/ADR-0659-commands-that-cannot-be-told-again-are-kept-in-order.md)).

use crate::model::COMMAND_QUEUE;
use crate::model::PlayerCommand;

use super::{IfFull, classify};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The most commands that wait for one client.
const MOST_KEPT: usize = 4 * COMMAND_QUEUE;

impl State {
    /// A command did not fit, or follows one that did not. Whether the client gets it all
    /// the same, because it is kept.
    pub(crate) fn hold_back(&mut self, player: EntityId, command: PlayerCommand) -> bool {
        match classify::if_full(&command) {
            IfFull::Due(held) => self.owe(player, held),
            IfFull::Drop => {}
            IfFull::Keep => return self.keep(player, command),
        }
        false
    }

    fn keep(&mut self, player: EntityId, command: PlayerCommand) -> bool {
        let kept = self.play.behind.entry(player).or_default();
        if kept.len() < MOST_KEPT {
            kept.push_back(command);
            return true;
        }
        tracing::warn!("a player reads too slowly; disconnecting");
        self.play.behind.remove(&player);
        // The edge ends the connection when its queue closes.
        self.clients.remove(&player);
        false
    }

    /// Queues what was kept, oldest first, as far as it fits.
    pub(crate) fn tell_kept(&mut self) {
        self.play
            .behind
            .retain(|player, _| self.clients.contains_key(player));
        let players: Vec<EntityId> = self.play.behind.keys().copied().collect();
        for player in players {
            let Some(mut kept) = self.play.behind.remove(&player) else {
                continue;
            };
            while let Some(command) = kept.pop_front() {
                if let Some(command) = self.offer_noted(player, command) {
                    kept.push_front(command);
                    break;
                }
            }
            if !kept.is_empty() {
                self.play.behind.insert(player, kept);
            }
        }
    }
}
