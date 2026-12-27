//! The scoreboard of the instance: objectives, scores, triggers and display slots that
//! selectors, plugins and every client share
//! ([ADR-0682](../../../docs/adr/ADR-0682-the-instance-keeps-the-scoreboard.md)).

mod apply;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::model::Text;
use crate::model::selector::Range;

/// The most objectives that the scoreboard holds.
pub const MAX_OBJECTIVES: usize = 256;
/// The most scores that the scoreboard holds, over all objectives.
pub const MAX_SCORES: usize = 65_536;
/// The most bytes of an objective's name.
const MAX_OBJECTIVE_NAME: usize = 128;
/// The most bytes of the name of who has a score.
const MAX_HOLDER: usize = 256;
/// Names that start so belong to what `host:display` shows one player.
const RESERVED: &str = "orewyn_";

/// Where a client shows an objective: vanilla's number of the slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Slot(u8);

impl Slot {
    /// Beside the names in the tab list.
    pub const LIST: Self = Self(0);
    /// At the side of the screen.
    pub const SIDEBAR: Self = Self(1);
    /// Under the name tags.
    pub const BELOW_NAME: Self = Self(2);
    /// The number of the sidebar of the first team colour.
    const FIRST_TEAM: u8 = 3;

    /// The slot that vanilla names `list`, `sidebar`, `below_name` or `sidebar.team.red`.
    ///
    /// # Errors
    ///
    /// No slot has the name.
    pub fn parse(name: &str) -> Result<Self, String> {
        let team = || {
            let color = name.strip_prefix("sidebar.team.")?;
            let at = crate::model::TEAM_COLORS.iter().position(|c| *c == color)?;
            u8::try_from(at).ok().map(|at| Self(Self::FIRST_TEAM + at))
        };
        match name {
            "list" => Ok(Self::LIST),
            "sidebar" => Ok(Self::SIDEBAR),
            "below_name" => Ok(Self::BELOW_NAME),
            _ => team().ok_or_else(|| format!("no display slot `{name}`")),
        }
    }

    /// The number that the client knows the slot by.
    #[must_use]
    pub fn number(self) -> i32 {
        i32::from(self.0)
    }
}

/// One named set of scores.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Objective {
    /// The line that a client shows above the scores.
    pub title: Text,
    /// Whether the tab list draws the numbers as hearts.
    pub hearts: bool,
    /// Whether players set their own scores, once for each time it is enabled.
    pub trigger: bool,
}

/// One score.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Score {
    /// The number.
    pub value: i32,
    /// Whether the holder can use the trigger.
    pub enabled: bool,
}

/// One change of the scoreboard that a plugin asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum ScoreChange {
    /// Adds an objective, or changes it and keeps its scores.
    SetObjective(String, Objective),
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
    },
}

/// The scoreboard. Clients hold only the objectives that a slot shows, as vanilla's do.
#[derive(Debug, Default)]
pub struct Scoreboard {
    objectives: BTreeMap<String, Objective>,
    /// The scores of each objective, by holder.
    scores: BTreeMap<String, BTreeMap<String, Score>>,
    slots: BTreeMap<Slot, String>,
    /// The number of all scores.
    held: usize,
}

impl Scoreboard {
    /// The objectives, by name.
    pub fn objectives(&self) -> impl Iterator<Item = (&String, &Objective)> {
        self.objectives.iter()
    }

    /// The score of a holder for an objective.
    #[must_use]
    pub fn score(&self, holder: &str, objective: &str) -> Option<Score> {
        self.scores.get(objective)?.get(holder).copied()
    }

    /// The scores of an objective, by holder.
    pub fn scores(&self, objective: &str) -> impl Iterator<Item = (&String, &Score)> {
        self.scores.get(objective).into_iter().flatten()
    }

    /// The objective that a slot shows.
    #[must_use]
    pub fn shown(&self, slot: Slot) -> Option<&str> {
        self.slots.get(&slot).map(String::as_str)
    }

    /// Whether a holder has a score in every range of a selector's `scores=`.
    #[must_use]
    pub fn matches(&self, holder: &str, ranges: &[(String, Range)]) -> bool {
        ranges.iter().all(|(objective, range)| {
            self.score(holder, objective)
                .is_some_and(|s| range.holds(f64::from(s.value)))
        })
    }

    fn is_shown(&self, objective: &str) -> bool {
        self.slots.values().any(|o| o == objective)
    }

    /// What a client that just joined must be told.
    #[must_use]
    pub fn snapshot(&self) -> Vec<ScoreboardUpdate> {
        let mut updates = Vec::new();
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
        updates.extend(
            self.scores(name)
                .map(|(holder, score)| ScoreboardUpdate::Score {
                    holder: holder.clone(),
                    objective: name.to_owned(),
                    value: Some(score.value),
                }),
        );
        updates
    }
}

/// Checks the name of an objective: one word of at most 128 bytes that is not reserved.
///
/// # Errors
///
/// What is wrong with it.
pub fn objective_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > MAX_OBJECTIVE_NAME || name.contains(char::is_whitespace) {
        return Err(format!(
            "an objective name is one word of at most {MAX_OBJECTIVE_NAME} bytes, not `{name}`"
        ));
    }
    if name.starts_with(RESERVED) {
        return Err(format!("objective names that start `{RESERVED}` are reserved"));
    }
    Ok(())
}

/// Checks the name of who has a score.
///
/// # Errors
///
/// What is wrong with it.
pub fn holder_name(holder: &str) -> Result<(), String> {
    if holder.is_empty() || holder.len() > MAX_HOLDER {
        return Err(format!("a score holder is 1 to {MAX_HOLDER} bytes"));
    }
    Ok(())
}
