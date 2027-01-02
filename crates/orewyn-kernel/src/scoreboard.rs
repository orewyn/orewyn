//! The scoreboard of the instance: changes it and tells every client
//! ([ADR-0719](../../../docs/adr/ADR-0719-the-instance-keeps-the-scoreboard.md)).

use crate::model::PlayerCommand;
use crate::model::board::BoardCommand;
use crate::model::scoreboard::{ScoreChange, ScoreboardUpdate, TeamChange};
use orewyn_contracts::logs::{self, Quote};
use std::sync::Arc;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::tick::world::Held;

impl State {
    /// Applies a change and adds to `updates` what the clients must be told.
    pub(crate) fn change_scoreboard(
        &mut self,
        change: ScoreChange,
        updates: &mut Vec<ScoreboardUpdate>,
    ) {
        match self.worlds.change_scoreboard(change) {
            Ok(more) => updates.extend(more),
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

    /// Starts with the scoreboard of the save.
    pub(crate) fn load_saved_scoreboard(&mut self) {
        let saved = std::mem::take(&mut Arc::make_mut(&mut self.player_settings).saved_scoreboard);
        self.worlds.load_scoreboard(saved);
    }

    /// Writes the scoreboard if it changed, and returns what was not written.
    pub(crate) fn save_scoreboard(&mut self) -> Vec<String> {
        let Some(store) = self.player_settings.scoreboard.clone() else {
            return Vec::new();
        };
        let Some(changed) = self.worlds.take_changed_scoreboard() else {
            return Vec::new();
        };
        let Err(e) = store.save(&changed) else {
            return Vec::new();
        };
        tracing::error!(exception.message = %e, "cannot save the scoreboard");
        self.worlds.keep_changed_scoreboard();
        self.save_failed(1);
        vec!["the scoreboard".to_owned()]
    }

    /// Ends the scores and the team of an entity that dies or is taken away for good, as
    /// vanilla does.
    /// A player is not in the entity table, and keeps its scores.
    pub(crate) fn forget_scores(&mut self, id: EntityId) {
        let Some(entity) = self.entities.all.get(&id) else {
            return;
        };
        let (holder, world) = (entity.uuid.to_string(), entity.world().clone());
        self.at_step_end(&world, Held::ForgetScores(holder));
    }

    /// Ends the scores and the team of `holder`, and tells every client.
    pub(crate) fn end_scores(&mut self, holder: String) {
        let mut updates = Vec::new();
        let leave = ScoreChange::Team(TeamChange::Leave(holder.clone()));
        self.change_scoreboard(leave, &mut updates);
        self.change_scoreboard(ScoreChange::RemoveScore(holder, None), &mut updates);
        self.tell_scoreboard(&updates);
    }

    /// Tells every client the updates, as one command each: a client's queue is short.
    pub(crate) fn tell_scoreboard(&mut self, updates: &[ScoreboardUpdate]) {
        if updates.is_empty() {
            return;
        }
        let players: Vec<EntityId> = self.clients.keys().copied().collect();
        for player in players {
            self.send_scoreboard(player, updates.to_vec());
        }
    }

    /// Shows a player that just joined what the slots show.
    pub(crate) fn join_scoreboard(&mut self, player: EntityId) {
        let updates = self.worlds.scoreboard_snapshot();
        if !updates.is_empty() {
            self.send_scoreboard(player, updates);
        }
    }

    fn send_scoreboard(&mut self, player: EntityId, updates: Vec<ScoreboardUpdate>) {
        let command = Box::new(BoardCommand::Shared(updates));
        self.send_command(player, PlayerCommand::Board(command));
    }
}
