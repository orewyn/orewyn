//! The scoreboard of the instance: objectives, scores, triggers and display slots that
//! selectors, plugins and every client share
//! ([ADR-0719](../../../docs/adr/ADR-0719-the-instance-keeps-the-scoreboard.md)).

mod apply;
mod holders;
mod looks;
mod objective;
mod slot;
mod store;
mod teams;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

pub use looks::{
    DUMMY, NumberFormat, ObjectiveOption, ScoreLook, ScoreLooks, TRIGGER, criterion_name,
};
pub use objective::{Objective, ObjectiveBasics, holder_name, objective_name};
pub use orewyn_shared::world::Score;
pub use slot::Slot;
pub use store::ScoreboardStore;
pub use teams::{MAX_TEAM_MEMBERS, MAX_TEAMS, Team, TeamChange, TeamUpdate, Teams, team_name};

/// The most objectives that the scoreboard holds.
pub const MAX_OBJECTIVES: usize = 256;
/// The most scores that the scoreboard holds, over all objectives.
pub const MAX_SCORES: usize = 65_536;

/// One change of the scoreboard that a plugin asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum ScoreChange {
    /// Adds an objective, or changes it and keeps its scores.
    SetObjective(String, ObjectiveBasics),
    /// Changes one thing of an objective.
    ObjectiveOption(String, ObjectiveOption),
    /// Changes what a score looks like. A score that is not there starts at 0.
    ScoreLook {
        /// A player's name or an entity's UUID.
        holder: String,
        /// The objective.
        objective: String,
        /// What changes.
        look: ScoreLook,
    },
    /// Removes an objective with its scores and the slots that show it.
    RemoveObjective(String),
    /// Sets or adds to the score of a holder for an objective.
    Score {
        /// A player's name or an entity's UUID.
        holder: String,
        /// The objective.
        objective: String,
        /// The number.
        value: i32,
        /// Whether `value` is added to the score.
        add: bool,
    },
    /// Removes the score of a holder for an objective, or all its scores for `None`.
    RemoveScore(String, Option<String>),
    /// Lets a holder use a trigger, or takes that away.
    SetTrigger {
        /// Who.
        holder: String,
        /// The trigger objective.
        objective: String,
        /// Whether it can be used.
        enabled: bool,
    },
    /// Uses an enabled trigger once: sets or adds, and disables it.
    TakeTrigger {
        /// Who.
        holder: String,
        /// The trigger objective.
        objective: String,
        /// The number.
        value: i32,
        /// Whether `value` is added to the score.
        add: bool,
    },
    /// Shows an objective in a slot, or nothing for `None`.
    Display(Slot, Option<String>),
    /// Changes the teams.
    Team(TeamChange),
}

/// What a client must be told after a change.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ScoreboardUpdate {
    /// An objective that a slot shows from now on, or one that changed.
    Objective {
        /// Its name.
        name: String,
        /// How it looks.
        objective: Objective,
        /// Whether the client has it already.
        changed: bool,
    },
    /// No slot shows the objective, or it is gone.
    Remove(String),
    /// The objective of a slot, or none.
    Display(Slot, Option<String>),
    /// A score, or its end.
    Score {
        /// Who.
        holder: String,
        /// The objective.
        objective: String,
        /// The number, or `None` once the score is gone.
        value: Option<i32>,
        /// What it looks like.
        looks: ScoreLooks,
    },
    /// A change of the teams.
    Team(TeamUpdate),
}

/// One score with what it looks like.
#[derive(Debug, Clone, Default)]
struct Held {
    score: Score,
    looks: ScoreLooks,
}

/// The scoreboard. Clients hold only the objectives that a slot shows, as vanilla's do.
#[derive(Debug, Clone, Default)]
pub struct Scoreboard {
    objectives: BTreeMap<String, Objective>,
    /// The scores of each objective, by holder.
    scores: BTreeMap<String, BTreeMap<String, Held>>,
    slots: BTreeMap<Slot, String>,
    /// The number of all scores.
    held: usize,
    /// Whether a change applied since [`Self::take_changed`].
    changed: bool,
    teams: Teams,
}

impl Scoreboard {
    /// The teams.
    #[must_use]
    pub fn teams(&self) -> &Teams {
        &self.teams
    }

    /// The objectives, by name.
    pub fn objectives(&self) -> impl Iterator<Item = (&String, &Objective)> {
        self.objectives.iter()
    }

    /// The objective of a name.
    #[must_use]
    pub fn objective(&self, name: &str) -> Option<&Objective> {
        self.objectives.get(name)
    }

    /// The score of a holder for an objective.
    #[must_use]
    pub fn score(&self, holder: &str, objective: &str) -> Option<Score> {
        Some(self.scores.get(objective)?.get(holder)?.score)
    }

    /// The scores of an objective, by holder.
    pub fn scores(&self, objective: &str) -> impl Iterator<Item = (&String, &Score)> {
        let held = self.scores.get(objective).into_iter().flatten();
        held.map(|(holder, held)| (holder, &held.score))
    }

    /// What the score of a holder for an objective looks like.
    #[must_use]
    pub fn looks(&self, holder: &str, objective: &str) -> Option<&ScoreLooks> {
        Some(&self.scores.get(objective)?.get(holder)?.looks)
    }

    /// The objective that a slot shows.
    #[must_use]
    pub fn shown(&self, slot: Slot) -> Option<&str> {
        self.slots.get(&slot).map(String::as_str)
    }

    fn is_shown(&self, objective: &str) -> bool {
        self.slots.values().any(|o| o == objective)
    }

    /// What a client that just joined must be told.
    #[must_use]
    pub fn snapshot(&self) -> Vec<ScoreboardUpdate> {
        let teams = self.teams.snapshot().into_iter();
        let mut updates: Vec<_> = teams.map(ScoreboardUpdate::Team).collect();
        let mut sent = std::collections::BTreeSet::new();
        for name in self.slots.values() {
            if sent.insert(name) {
                updates.extend(self.introduce(name));
            }
        }
        let slots = self.slots.iter();
        updates.extend(slots.map(|(&s, o)| ScoreboardUpdate::Display(s, Some(o.clone()))));
        updates
    }

    /// An objective with its scores, for a client that does not have it.
    fn introduce(&self, name: &str) -> Vec<ScoreboardUpdate> {
        let Some(objective) = self.objectives.get(name) else {
            return Vec::new();
        };
        let mut updates = vec![ScoreboardUpdate::Objective {
            name: name.to_owned(),
            objective: objective.clone(),
            changed: false,
        }];
        let scores = self.scores.get(name).into_iter().flatten();
        updates.extend(scores.map(|(holder, held)| ScoreboardUpdate::Score {
            holder: holder.clone(),
            objective: name.to_owned(),
            value: Some(held.score.value),
            looks: held.looks.clone(),
        }));
        updates
    }
}
