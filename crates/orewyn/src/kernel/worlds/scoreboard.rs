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
    pub(crate) fn scoreboard(&self) -> Result<RwLockReadGuard<'_, Scoreboard>, String> {
        self.scoreboard.read().map_err(|_| lock_err())
    }

    /// Queues a change for the end of the plugin calls.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub(crate) fn queue_scoreboard(
        &self,
        by: &Sender<'_>,
        change: ScoreChange,
    ) -> Result<(), String> {
        self.push(by, Op::Scoreboard(Box::new(change)))
    }

    /// Applies a change and says what the clients must be told.
    pub(in crate::kernel) fn change_scoreboard(
        &self,
        change: ScoreChange,
    ) -> Result<Vec<ScoreboardUpdate>, String> {
        let mut held = self.scoreboard.write().map_err(|_| lock_err())?;
        held.apply(change)
    }

    /// Starts with the scoreboard that was saved.
    pub(in crate::kernel) fn load_scoreboard(&self, saved: Scoreboard) {
        if let Ok(mut held) = self.scoreboard.write() {
            *held = saved;
        }
    }

    /// A copy of the scoreboard, if it changed since the last call.
    pub(in crate::kernel) fn take_changed_scoreboard(&self) -> Option<Scoreboard> {
        let mut held = self.scoreboard.write().ok()?;
        held.take_changed().then(|| held.clone())
    }

    pub(in crate::kernel) fn keep_changed_scoreboard(&self) {
        if let Ok(mut held) = self.scoreboard.write() {
            held.keep_changed();
        }
    }

    pub(in crate::kernel) fn scoreboard_snapshot(&self) -> Vec<ScoreboardUpdate> {
        self.scoreboard().map(|s| s.snapshot()).unwrap_or_default()
    }

    /// Whether a holder is in the team, or in none when `team` is empty.
    pub(in crate::kernel) fn in_team(&self, holder: &str, team: &str) -> bool {
        self.scoreboard()
            .is_ok_and(|s| s.teams().of(holder).unwrap_or_default() == team)
    }

    /// Whether the team of two players keeps one from hurting the other.
    pub(in crate::kernel) fn team_spares(&self, attacker: &str, target: &str) -> bool {
        self.scoreboard()
            .is_ok_and(|s| s.teams().spares(attacker, target))
    }

    /// Whether a holder has a score in every range.
    pub(in crate::kernel) fn has_scores(&self, holder: &str, ranges: &[(String, Range)]) -> bool {
        self.scoreboard().is_ok_and(|s| s.matches(holder, ranges))
    }
}
