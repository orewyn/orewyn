//! The calls of the management protocol, answered at the start of a tick.

use crate::model::{ManagedPlayer, ManagementCall, ManagementReply};

use crate::kernel::tick::State;

impl State {
    /// Answers a call of the management protocol.
    pub(crate) fn manage(&mut self, call: ManagementCall) -> ManagementReply {
        match call {
            ManagementCall::Status => {
                let mut players: Vec<ManagedPlayer> = self
                    .players
                    .iter()
                    .map(|(id, entity)| ManagedPlayer {
                        id: *id,
                        name: self.player_name(*entity),
                    })
                    .collect();
                players.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
                ManagementReply::Status(players)
            }
        }
    }
}
