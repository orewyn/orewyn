//! The scoreboard of the instance: changes it and tells every client
//! ([ADR-0688](../../../docs/adr/ADR-0688-the-instance-keeps-the-scoreboard.md)).

use crate::model::board::BoardCommand;
use crate::model::scoreboard::{ScoreChange, ScoreboardUpdate};
use crate::model::PlayerCommand;
use crate::plugin::logs::{self, Quote};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    pub(crate) fn change_scoreboard(&mut self, change: ScoreChange) {
        match self.worlds.change_scoreboard(change) {
            Ok(updates) => {
                let players: Vec<EntityId> = self.clients.keys().copied().collect();
                for player in players {
                    self.tell_scoreboard(player, updates.iter().cloned());
                }
            }
            Err(why) => {
                if logs::admits(&self.asked.by, Quote::Refusal) {
                    tracing::warn!(
                        exception.message = %logs::cut(why),
                        "a change of the scoreboard failed"
                    );
                }
            }
        }
    }

    /// Shows a player that just joined what the slots show.
    pub(crate) fn join_scoreboard(&mut self, player: EntityId) {
        let updates = self.worlds.scoreboard_snapshot();
        self.tell_scoreboard(player, updates);
    }

    fn tell_scoreboard(
        &mut self,
        player: EntityId,
        updates: impl IntoIterator<Item = ScoreboardUpdate>,
    ) {
        for update in updates {
            let command = Box::new(BoardCommand::Shared(update));
            self.send_command(player, PlayerCommand::Board(command));
        }
    }
}
