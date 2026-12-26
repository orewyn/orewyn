//! A setting that a client holds until it is told another. It stays due until the player's
//! command queue takes it, so a full queue only delays it. Its value is read as it is sent.

use crate::model::PlayerCommand;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// A setting that a client holds, in the order in which the due ones are sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Held {
    SimulationDistance,
    ViewDistance,
}

impl State {
    /// Every client is to be told the setting.
    pub(crate) fn owe_all(&mut self, held: Held) {
        let players = self.clients.keys();
        self.play.due.extend(players.map(|&player| (player, held)));
    }

    /// One client is to be told the setting.
    pub(crate) fn owe(&mut self, player: EntityId, held: Held) {
        self.play.due.insert((player, held));
    }

    /// Whether the client has not been told the setting yet.
    pub(crate) fn owes(&self, player: EntityId, held: Held) -> bool {
        self.play.due.contains(&(player, held))
    }

    /// Queues what is due, and keeps what does not fit.
    pub(crate) fn tell_due(&mut self) {
        self.play
            .due
            .retain(|(player, _)| self.clients.contains_key(player));
        for (player, held) in self.play.due.clone() {
            self.tell_held(player, held);
        }
    }

    /// Queues one setting of one client, if it is due.
    pub(crate) fn tell_held(&mut self, player: EntityId, held: Held) {
        if !self.owes(player, held) {
            return;
        }
        let command = match held {
            Held::SimulationDistance => {
                PlayerCommand::SimulationDistance(self.cfg.simulation_distance)
            }
            Held::ViewDistance => PlayerCommand::ViewDistance(self.player_settings.view_distance),
        };
        if self.send_command(player, command) {
            self.play.due.remove(&(player, held));
        }
    }
}
