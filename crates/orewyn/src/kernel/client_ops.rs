//! Applies the client changes that plugins asked for
//! ([ADR 0111](../../../docs/adr/0111-host-clients-and-the-setback-rule.md)).

use crate::model::{Abilities, PlayerCommand};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;

impl State {
    /// Applies one change: updates what plugins read, then tells the client.
    pub(crate) fn apply_client(&mut self, entity: EntityId, op: ClientOp) {
        if !self.clients.contains_key(&entity) {
            return;
        }
        let command = match op {
            ClientOp::Kick(reason) => PlayerCommand::Kick(reason),
            ClientOp::Disconnect(reason) => PlayerCommand::Disconnect(reason),
            ClientOp::Teleport { position, rotation } => {
                // The kernel's position is the target from this tick on.
                let finite = position.iter().all(|v| v.is_finite())
                    && rotation.iter().all(|v| v.is_finite());
                if let (Some(old), true) = (self.parts.positions.get(&entity).copied(), finite) {
                    self.set_position(entity, old.moved(Some(position), Some(rotation)));
                }
                self.actions.teleported(entity);
                PlayerCommand::Teleport { position, rotation }
            }
            ClientOp::GameMode(mode) => {
                let abilities = Abilities::of(mode);
                self.worlds.set_client(entity, |row| {
                    row.mode = mode;
                    row.abilities = abilities;
                });
                PlayerCommand::GameMode(mode, abilities)
            }
            ClientOp::Show(command) => command,
            ClientOp::Abilities(abilities) => {
                self.worlds
                    .set_client(entity, |row| row.abilities = abilities);
                PlayerCommand::Abilities(abilities)
            }
        };
        self.send_command(entity, command);
    }
}
