//! The scoreboard of the instance as plugins and the kernel reach it.

use std::sync::RwLockReadGuard;

use crate::model::scoreboard::{ScoreChange, Scoreboard, ScoreboardUpdate};
use crate::model::selector::Range;

use super::{Op, Sender, Worlds, lock_err};

impl Worlds {
    /// The scoreboard, as the last changes left it.
    ///
    /// # Errors
    ///
    /// A poisoned lock.
    pub fn scoreboard(&self) -> Result<RwLockReadGuard<'_, Scoreboard>, String> {
        self.scoreboard.read().map_err(|_| lock_err())
    }

    /// Queues a change for the end of the plugin calls.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub fn queue_scoreboard(&self, by: &Sender<'_>, change: ScoreChange) -> Result<(), String> {
        self.push(by, Op::Scoreboard(Box::new(change)))
    }

    /// Applies a change and says what the clients must be told.
    pub(crate) fn change_scoreboard(
        &self,
        change: ScoreChange,
    ) -> Result<Vec<ScoreboardUpdate>, String> {
        let mut held = self.scoreboard.write().map_err(|_| lock_err())?;
        held.apply(change)
    }

    /// Starts with the scoreboard that was saved.
    pub(crate) fn load_scoreboard(&self, saved: Scoreboard) {
        if let Ok(mut held) = self.scoreboard.write() {
            *held = saved;
        }
    }

    /// A copy of the scoreboard, if it changed since the last call.
    pub(crate) fn take_changed_scoreboard(&self) -> Option<Scoreboard> {
        let mut held = self.scoreboard.write().ok()?;
        held.take_changed().then(|| held.clone())
    }

    pub(crate) fn keep_changed_scoreboard(&self) {
        if let Ok(mut held) = self.scoreboard.write() {
            held.keep_changed();
        }
    }

    pub(crate) fn scoreboard_snapshot(&self) -> Vec<ScoreboardUpdate> {
        self.scoreboard().map(|s| s.snapshot()).unwrap_or_default()
    }

    /// Whether a holder is in the team, or in none when `team` is empty.
    pub(crate) fn in_team(&self, holder: &str, team: &str) -> bool {
        self.scoreboard()
            .is_ok_and(|s| s.teams().of(holder).unwrap_or_default() == team)
    }

    /// Whether the team of two players keeps one from hurting the other.
    pub(crate) fn team_spares(&self, attacker: &str, target: &str) -> bool {
        self.scoreboard()
            .is_ok_and(|s| s.teams().spares(attacker, target))
    }

    /// Whether the team of a player that died lets another player read of it.
    pub(crate) fn tells_death(&self, dead: &str, other: &str) -> bool {
        self.scoreboard()
            .is_ok_and(|s| s.teams().tells_death(dead, other))
    }

    /// Whether a holder has a score in every range.
    pub(crate) fn has_scores(&self, holder: &str, ranges: &[(String, Range)]) -> bool {
        self.scoreboard().is_ok_and(|s| s.matches(holder, ranges))
    }
}
